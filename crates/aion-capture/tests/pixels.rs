#![cfg(all(target_os = "macos", feature = "metal"))]

use aion_capture::gpu::{ConfirmedTap, Format, Tap};
use aion_color::{output::View, video};
use aion_metal::device::{Gpu, Texture, TextureDesc};
use anyhow::{Result, ensure};
use half::f16;

fn texture(gpu: &Gpu, w: u32, h: u32) -> Result<Texture> {
    gpu.texture(TextureDesc {
        width: w,
        height: h,
        format: aion_metal::format::Format::Rgba16Float,
        mips: 1,
        samples: 1,
    })
}
fn upload(gpu: &Gpu, image: &Texture, rgb: &[[f64; 3]]) -> Result<()> {
    let data: Vec<u8> = rgb
        .iter()
        .flat_map(|&[r, g, b]| {
            [r, g, b, 1.]
                .map(f16::from_f64)
                .into_iter()
                .flat_map(f16::to_le_bytes)
        })
        .collect();
    gpu.write_texture(image, 0, &data)
}
#[test]
fn compare_to_reference() -> Result<()> {
    let gpu = Gpu::new()?;
    let mut worst = [0; 4];
    let mut pixels = 0;
    for (w, h) in [(2, 2), (34, 18), (258, 104), (552, 66)] {
        let scene = texture(&gpu, w as u32, h as u32)?;
        let mut rgb = vec![[0.; 3]; w * h];
        for (i, p) in rgb.iter_mut().enumerate() {
            let k = i as f64 / (w * h) as f64;
            let r = libm::sin(k * 21.) * 0.65;
            let s = if i % 17 == 0 { 40. } else { 1. };
            let c = match i % 11 {
                0 => [0.; 3],
                1 => [1.; 3],
                2 => [1., 0., 0.],
                3 => [0., 0., 1.],
                4 => [0., 1., 0.],
                5 => [0.001, k, r],
                6 => [0.23, 0.06, 0.004],
                7 => [k * 5.; 3],
                8 => [k * 0.1; 3],
                _ => [s * (r + 0.25), s * k, s * (1. - k)],
            };
            *p = c.map(|x| f16::from_f64(x).to_f64());
        }
        upload(&gpu, &scene, &rgb)?;
        let mut tap = Tap::new(&gpu, &scene, Format::P010)?;
        assert_eq!(tap.bytes(), w * h * 3);
        let mut data = Vec::new();
        tap.write(&gpu, &mut data)?;
        let read = |i: usize| {
            let n = u16::from_le_bytes([data[i * 2], data[i * 2 + 1]]);
            assert_eq!(n & 63, 0);
            i32::from(n >> 6)
        };
        let values = rgb.iter().copied().map(video::pq_codes).collect::<Vec<_>>();
        for (i, c) in values.iter().enumerate() {
            worst[0] = worst[0].max((read(i) - c[0].round() as i32).abs());
            if i % 2 == 0 && (i / w) % 2 == 0 {
                let uv = w * h + (i / w / 2) * w + i % w;
                for j in 1..3 {
                    let mean =
                        (c[j] + values[i + 1][j] + values[i + w][j] + values[i + w + 1][j]) * 0.25;
                    worst[j] = worst[j].max((read(uv + j - 1) - mean.round() as i32).abs());
                }
            }
        }
        let mut sdr = Tap::new(&gpu, &scene, Format::Rgba)?;
        let mut out = vec![];
        sdr.write(&gpu, &mut out)?;
        assert_eq!(out.len(), 4 * w * h);
        for (&c, v) in rgb.iter().zip(out.as_chunks::<4>().0) {
            for (a, b) in View::SDR.encode(c).into_iter().zip(v) {
                worst[3] = worst[3].max(((a * 255.).round() as i32 - i32::from(*b)).abs());
            }
            assert_eq!(v[3], 255);
        }
        let mut sdr = sdr.confirmed()?;
        let mut picture = vec![];
        assert_eq!(sdr.write(&gpu, |_| Ok(()), &mut picture)?, 2);
        assert_eq!(picture, out);
        let original = rgb[w * h - 1];
        let mut short = [0u8; 3];
        assert!(tap.write(&gpu, &mut short[..]).is_err());
        for invalid in [f64::NAN, f64::INFINITY] {
            rgb[w * h - 1][1] = invalid;
            upload(&gpu, &scene, &rgb)?;
            let mut out = vec![];
            assert!(tap.write(&gpu, &mut out).is_err());
            assert!(out.is_empty());
        }
        rgb[w * h - 1][1] = 0.;
        upload(&gpu, &scene, &rgb)?;
        tap.write(&gpu, std::io::sink())?;
        rgb[w * h - 1] = original;
        let mut tap = tap.confirmed()?;
        assert_eq!(tap.bytes(), data.len());
        let mut bad = rgb.clone();
        bad[0] = if rgb[0][0] > 0.5 { [0.; 3] } else { [1.; 3] };
        let mut pass = 0;
        picture.clear();
        let draws = tap.write(
            &gpu,
            |_| {
                pass += 1;
                upload(&gpu, &scene, if pass == 2 { &bad } else { &rgb })
            },
            &mut picture,
        )?;
        assert_eq!((pass, draws), (4, 4));
        assert_eq!(picture, data);
        pass = 0;
        picture.clear();
        let err = tap
            .write(
                &gpu,
                |_| {
                    pass += 1;
                    upload(&gpu, &scene, if pass % 2 == 0 { &bad } else { &rgb })
                },
                &mut picture,
            )
            .unwrap_err();
        assert!(err.to_string().contains("unstable GPU picture"));
        assert_eq!(pass, ConfirmedTap::MAX_DRAWS);
        assert!(picture.is_empty());
        assert!(
            tap.write(&gpu, |_| anyhow::bail!("cancel"), &mut picture)
                .is_err()
        );
        assert!(tap.write(&gpu, |_| Ok(()), &mut short[..]).is_err());
        assert_eq!(tap.write(&gpu, |_| Ok(()), &mut picture)?, 2);
        assert_eq!(picture, data);
        pixels += w * h;
    }
    eprintln!(
        "{} Metal {pixels} pixels, worst Y/Cb/Cr/sRGB = {worst:?}",
        gpu.info.name
    );
    ensure!(
        worst.into_iter().max().unwrap() <= 1,
        "outside one code value"
    );
    Ok(())
}

#[test]
fn faults_in_many_blocks_and_threadgroups_stop_the_frame() -> Result<()> {
    let gpu = Gpu::new()?;
    let (w, h) = (34, 18);
    let scene = texture(&gpu, w as u32, h as u32)?;
    let clean: Vec<[f64; 3]> = (0..w * h)
        .map(|i| [0.25, (i % 7) as f64 * 0.1, 0.5])
        .collect();
    for format in [Format::P010, Format::Rgba] {
        upload(&gpu, &scene, &clean)?;
        let mut tap = Tap::new(&gpu, &scene, format)?;
        let mut want = Vec::new();
        tap.write(&gpu, &mut want)?;
        for bad in [
            vec![(0, 0)],
            vec![(33, 17), (0, 17)],
            vec![(1, 1), (9, 9), (17, 2), (25, 16), (33, 0)],
        ] {
            for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                let mut rgb = clean.clone();
                for &(x, y) in &bad {
                    rgb[y * w + x][(x + y) % 3] = value;
                }
                upload(&gpu, &scene, &rgb)?;
                let mut out = Vec::new();
                let err = tap.write(&gpu, &mut out).unwrap_err();
                ensure!(
                    err.to_string().contains("nonfinite") && out.is_empty(),
                    "{format:?} {bad:?} {value}: {err}"
                );
            }
        }
        upload(&gpu, &scene, &clean)?;
        let mut again = Vec::new();
        tap.write(&gpu, &mut again)?;
        ensure!(again == want, "{format:?} frame after a fault differs");
    }
    Ok(())
}
