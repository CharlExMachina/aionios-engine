use aion_capture_gpu::{ConfirmedTap, Format, Tap};
use aion_color::{output::View, video};
use anyhow::{Result, ensure};
use half::f16;
use wgpu::{Device, Queue};

const REQUIRE: &str = "AION_CAPTURE_GPU_REQUIRE";

fn required() -> bool {
    match std::env::var(REQUIRE) {
        Err(std::env::VarError::NotPresent) => false,
        Ok(v) if v.is_empty() || v == "0" => false,
        Ok(v) if v == "1" => true,
        Ok(v) => panic!("{REQUIRE}={v:?}: expected 0 or 1"),
        Err(e) => panic!("{REQUIRE}: {e}"),
    }
}

fn skip(reason: impl std::fmt::Display) -> Result<()> {
    ensure!(
        !required(),
        "{REQUIRE}=1 but no native graphics adapter is available: {reason}"
    );
    println!("SKIPPED GPU signal check: {reason} (set {REQUIRE}=1 to make this a failure)");
    Ok(())
}

fn texture(device: &Device, w: u32, h: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("signal probes"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
fn upload(queue: &Queue, image: &wgpu::Texture, rgb: &[[f64; 3]]) {
    let data: Vec<u8> = rgb
        .iter()
        .flat_map(|&[r, g, b]| {
            [r, g, b, 1.]
                .map(f16::from_f64)
                .into_iter()
                .flat_map(f16::to_le_bytes)
        })
        .collect();
    queue.write_texture(
        image.as_image_copy(),
        &data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8 * image.width()),
            rows_per_image: None,
        },
        image.size(),
    );
}
#[test]
fn compare_to_reference() -> Result<()> {
    pollster::block_on(async {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = if cfg!(target_os = "macos") {
            wgpu::Backends::METAL
        } else {
            wgpu::Backends::VULKAN
        };
        let instance = wgpu::Instance::new(desc);
        let adapter = match instance.request_adapter(&Default::default()).await {
            Ok(adapter) => adapter,
            Err(reason) => return skip(reason),
        };
        let (device, queue) = adapter.request_device(&Default::default()).await?;
        let mut worst = [0; 4];
        let mut pixels = 0;
        for (w, h) in [(2, 2), (34, 18), (258, 104), (552, 66)] {
            let scene = texture(&device, w as u32, h as u32);
            let mut rgb = vec![[0.; 3]; w * h];
            for (i, p) in rgb.iter_mut().enumerate() {
                let k = i as f64 / (w * h) as f64;
                let r = (k * 21.).sin() * 0.65;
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
            upload(&queue, &scene, &rgb);
            let mut tap = Tap::new(&device, &scene, Format::P010).await?;
            assert_eq!(tap.bytes(), w * h * 3);
            let mut data = Vec::new();
            tap.write(&device, &queue, &mut data)?;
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
                            (c[j] + values[i + 1][j] + values[i + w][j] + values[i + w + 1][j])
                                * 0.25;
                        worst[j] = worst[j].max((read(uv + j - 1) - mean.round() as i32).abs());
                    }
                }
            }
            let mut sdr = Tap::new(&device, &scene, Format::Rgba).await?;
            let mut out = vec![];
            sdr.write(&device, &queue, &mut out)?;
            assert_eq!(out.len(), 4 * w * h);
            for (&c, v) in rgb.iter().zip(out.as_chunks::<4>().0) {
                for (a, b) in View::SDR.encode(c).into_iter().zip(v) {
                    worst[3] = worst[3].max(((a * 255.).round() as i32 - i32::from(*b)).abs());
                }
                assert_eq!(v[3], 255);
            }
            let mut sdr = sdr.confirmed()?;
            let mut picture = vec![];
            assert_eq!(sdr.write(&device, &queue, |_| Ok(()), &mut picture)?, 2);
            assert_eq!(picture, out);
            let original = rgb[w * h - 1];
            let mut short = [0u8; 3];
            assert!(tap.write(&device, &queue, &mut short[..]).is_err());
            for invalid in [f64::NAN, f64::INFINITY] {
                rgb[w * h - 1][1] = invalid;
                upload(&queue, &scene, &rgb);
                let mut out = vec![];
                assert!(tap.write(&device, &queue, &mut out).is_err());
                assert!(out.is_empty());
            }
            rgb[w * h - 1][1] = 0.;
            upload(&queue, &scene, &rgb);
            tap.write(&device, &queue, std::io::sink())?;
            rgb[w * h - 1] = original;
            let mut tap = tap.confirmed()?;
            assert_eq!(tap.bytes(), data.len());
            let mut bad = rgb.clone();
            bad[0] = if rgb[0][0] > 0.5 { [0.; 3] } else { [1.; 3] };
            let mut pass = 0;
            picture.clear();
            let draws = tap.write(
                &device,
                &queue,
                |_| {
                    pass += 1;
                    upload(&queue, &scene, if pass == 2 { &bad } else { &rgb });
                    Ok(())
                },
                &mut picture,
            )?;
            assert_eq!((pass, draws), (4, 4));
            assert_eq!(picture, data);
            pass = 0;
            picture.clear();
            let err = tap
                .write(
                    &device,
                    &queue,
                    |_| {
                        pass += 1;
                        upload(&queue, &scene, if pass % 2 == 0 { &bad } else { &rgb });
                        Ok(())
                    },
                    &mut picture,
                )
                .unwrap_err();
            assert!(err.to_string().contains("unstable GPU picture"));
            assert_eq!(pass, ConfirmedTap::MAX_DRAWS);
            assert!(picture.is_empty());
            assert!(
                tap.write(&device, &queue, |_| anyhow::bail!("cancel"), &mut picture)
                    .is_err()
            );
            assert!(
                tap.write(&device, &queue, |_| Ok(()), &mut short[..])
                    .is_err()
            );
            assert_eq!(tap.write(&device, &queue, |_| Ok(()), &mut picture)?, 2);
            assert_eq!(picture, data);
            pixels += w * h;
        }
        eprintln!(
            "{} {:?} {pixels} pixels, worst Y/Cb/Cr/sRGB = {worst:?}",
            adapter.get_info().name,
            adapter.get_info().backend
        );
        ensure!(
            worst.into_iter().max().unwrap() <= 1,
            "outside one code value"
        );
        Ok(())
    })
}
