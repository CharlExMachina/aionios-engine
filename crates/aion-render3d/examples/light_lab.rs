//! Windowless GPU check. No display capability is inferred from offscreen float support.
#[cfg(target_family = "wasm")]
fn main() {}
#[cfg(not(target_family = "wasm"))]
fn main() -> anyhow::Result<()> {
    use aion_inspect::{gi, scene};
    use aion_render3d::{Renderer, wgpu};
    use anyhow::{Context, ensure};
    use image::{GrayImage, Luma, Rgb, Rgb32FImage};
    use std::{env, fs, path::PathBuf};
    let dest = PathBuf::from(
        env::args_os()
            .nth(1)
            .context("supply an output directory")?,
    );
    fs::create_dir_all(&dest)?;
    let r = pollster::block_on(Renderer::offscreen())?;
    let info = serde_json::json!({"backend":format!("{:?}",r.info.backend),"device":r.info.name,
        "kind":format!("{:?}",r.info.device_type),"float_attachment":r.float_attachment,
        "physical_display":"unmeasured"});
    aion_inspect::json(&dest.join("adapter.json"), &info)?;
    ensure!(
        r.float_attachment,
        "floating-point targets unavailable, cannot certify HDR"
    );
    let fmt = wgpu::TextureFormat::Rgba16Float;
    let shader = |frag: &str| [aion_render3d::FULLSCREEN_TRIANGLE, frag].join("\n");
    let signal_source = shader(include_str!("shaders/signal.wgsl"));
    let signal = pollster::block_on(r.fullscreen("signal", &signal_source, fmt))?;
    let target = r.target("calibration", 1025, 5, fmt)?;
    r.draw_fullscreen(&signal, &target, None);
    let samples = r.read(&target)?;
    let mut max_error = 0.;
    let mut last = 0;
    let mut regressions = 0;
    for (i, p) in samples[..4097].iter().enumerate() {
        ensure!(
            p.iter().all(|v| v.is_finite()) && p[2] == -0.25 && p[3] == 1.,
            "invalid GPU readback"
        );
        let expected = (aion_color::to_pq(i as f64 * 10000. / 4096.) * 1023.).round();
        let actual = (f64::from(p[0]) * 1023.).round();
        max_error = f64::max(max_error, (expected - actual).abs());
        if (actual as u16) < last {
            regressions += 1;
        }
        last = actual as u16;
    }
    let patches: Vec<_> = samples[4097..4106]
        .iter()
        .map(|v| (v[0] * 1023.).round() as u16)
        .collect();
    let patch_error = patches
        .iter()
        .zip([0, 153, 307, 520, 594, 668, 769, 923, 1023])
        .map(|(&a, b)| a.abs_diff(b))
        .max()
        .unwrap();
    let rejected =
        pollster::block_on(r.fullscreen("invalid candidate", "this is intentionally invalid", fmt))
            .is_err();
    r.draw_fullscreen(&signal, &target, None);
    let unchanged = samples == r.read(&target)?;
    // Check the final transfer independently from the standalone PQ kernel.
    // Includes signed and extreme luminance inputs, plus the SDR fallback.
    use aion_color::output::{Signal, View};
    let output = pollster::block_on(aion_render3d::output::OutputPass::new(&r))?;
    let dst = r.target("Output test", 1025, 5, fmt)?;
    let mut output_checks = vec![];
    let mut views_ok = true;
    for view in [
        View::select(203., &[]),
        View::hdr(Signal::Pq2020, 203., 1000.).unwrap(),
        View::hdr(Signal::ScRgb, 203., 1000.).unwrap(),
    ] {
        let binding = output.bind(&r, &target, view)?;
        ensure!(
            output.draw(&r, &binding, &target).is_err(),
            "input attachment alias accepted"
        );
        output.draw(&r, &binding, &dst)?;
        let values = r.read(&dst)?;
        let mut worst = 0_f64;
        for (rgb, actual) in samples.iter().zip(values) {
            let expected = view.encode([rgb[0] as f64, rgb[1] as f64, rgb[2] as f64]);
            ensure!(
                actual.iter().all(|v| v.is_finite()) && actual[3] == rgb[3],
                "invalid output pixel"
            );
            for i in 0..3 {
                worst = worst.max((f64::from(actual[i]) - expected[i]).abs());
            }
        }
        let limit = if view.signal() == Signal::ScRgb {
            0.008
        } else {
            1. / 1023.
        };
        views_ok &= worst <= limit;
        output_checks.push(serde_json::json!({"signal":format!("{:?}",view.signal()),"max_error":worst,"limit":limit}));
    }
    let n = 128;
    let spp = 128;
    let reference_spp = 2048;
    let gi_source = shader(include_str!("shaders/indirect.wgsl"))
        .replace("WIDTH_PLACEHOLDER", &format!("{n}.0"))
        .replace("SAMPLES_PLACEHOLDER", &format!("{spp}u"));
    let render = |seed: u32| -> anyhow::Result<Rgb32FImage> {
        let pipeline = pollster::block_on(r.fullscreen(
            "indirect",
            &gi_source.replace("OFFSET_PLACEHOLDER", &format!("{seed}u")),
            fmt,
        ))?;
        let target = r.target("bounced light", n, n, fmt)?;
        r.draw_fullscreen(&pipeline, &target, None);
        let pixels = r.read(&target)?;
        Ok(Rgb32FImage::from_fn(n, n, |x, y| {
            let [r, g, b, _] = pixels[(y * n + x) as usize];
            Rgb([r, g, b])
        }))
    };
    let indirect = render(73)?;
    let previous = render(929)?;
    let high = scene::render(n, reference_spp, 7)?;
    let reference = scene::buffer(n, &high, |p| p.indirect);
    let mask = GrayImage::from_fn(n, n, |x, y| {
        Luma([if high[(y * n + x) as usize].guard {
            255
        } else {
            0
        }])
    });
    for (name, img) in [
        ("gpu", &indirect),
        ("reference", &reference),
        ("previous", &previous),
    ] {
        img.save(dest.join(format!("{name}.exr")))?;
    }
    mask.save(dest.join("guard.png"))?;
    let report = gi::compare(&reference, &indirect, Some(&mask), Some(&previous), 0.10)?;
    report.write(&dest)?;
    let metrics = report.report;
    let passed = max_error <= 1.
        && patch_error <= 1
        && regressions == 0
        && rejected
        && unchanged
        && views_ok
        && metrics.invalid == 0
        && metrics.negative == 0
        && metrics.max_leak_y.is_some_and(|v| v < 1e-6)
        && metrics.relative_rmse.is_some_and(|v| v < 0.10)
        && metrics.temporal_rmse.is_some_and(|v| v < 0.012);
    let evidence = serde_json::json!({
        "passed":passed,"adapter":info,"patch_codes":patches,"ramp_samples":4097,"max_code_error":max_error,
        "decreasing_steps":regressions,"bad_shader_rejected":rejected,"previous_pass_intact":unchanged,
        "candidate_spp":spp,"reference_spp":reference_spp,"lighting":metrics,"output_checks":output_checks
    });
    aion_inspect::json(&dest.join("result.json"), &evidence)?;
    println!("{evidence}");
    ensure!(passed, "lighting or signal verification failed");
    Ok(())
}
