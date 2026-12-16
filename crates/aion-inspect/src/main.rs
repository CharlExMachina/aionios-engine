use aion_inspect::{
    hdr::{self, Config, Encoding},
    load_signal,
};
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use std::{env, path::Path, process::ExitCode};

const USAGE: &str =
    "aion-inspect hdr INPUT OUT --encoding srgb|scene709|linear709|linear2020|pq2020|scrgb
    [--peak VALUE] [--paper VALUE] [--roi X,Y,W,H] [--probe X,Y]...
    [--max-over COUNT] [--max-outside COUNT] [--max-negative COUNT]
aion-inspect gi REFERENCE.exr CANDIDATE.exr OUT [--mask MASK.png] [--previous PREVIOUS.exr]
    [--max-nrmse VALUE] [--max-leak VALUE] [--max-flicker VALUE] [--max-bias VALUE]
aion-inspect sequence OUT --encoding MODE --frame INPUT [--frame INPUT]...
    [--peak VALUE] [--max-over COUNT] [--max-frame-average VALUE] [--max-mean-step VALUE]
aion-inspect compare REFERENCE.png CANDIDATE.png OUT [--max-p95 VALUE] [--max-silhouette FRACTION]
aion-inspect lab OUT [--size WIDTH] [--reference-spp N] [--candidate-spp N]

Read the capture contract in docs/Inspection.md for signal units and defaults.
Exit 0 passed, 1 a quality gate failed with saved evidence, 2 bad input or tool failure.";

fn coords<const N: usize>(text: &str) -> Result<[u32; N]> {
    text.split(',')
        .map(str::parse)
        .collect::<Result<Vec<_>, _>>()?
        .try_into()
        .map_err(|_| anyhow::anyhow!("expected {N} comma-separated coordinates"))
}
fn pairs(args: &[String]) -> Result<impl Iterator<Item = (&str, &str)>> {
    ensure!(args.len().is_multiple_of(2), "missing option value");
    Ok(args
        .as_chunks::<2>()
        .0
        .iter()
        .map(|a| (a[0].as_str(), a[1].as_str())))
}
#[derive(Serialize)]
struct Verdict<'a, T> {
    passed: bool,
    failures: &'a [String],
    metrics: &'a T,
}
fn finish<T: Serialize>(out: &Path, metrics: &T, failures: &[String]) -> Result<bool> {
    let passed = failures.is_empty();
    let result = Verdict {
        passed,
        failures,
        metrics,
    };
    aion_inspect::json(&out.join("result.json"), &result)?;
    println!("{}", serde_json::to_string(&result)?);
    Ok(passed)
}
fn hdr(input: &str, out: &Path, args: &[String]) -> Result<bool> {
    let name = pairs(args)?
        .find(|(k, _)| *k == "--encoding")
        .context("declare --encoding explicitly")?
        .1;
    let encoding: Encoding = serde_json::from_value(name.into())?;
    let mut config = Config::new(encoding);
    let (mut over, mut outside, mut negative) = (None, None, None);
    for (key, value) in pairs(args)? {
        match key {
            "--encoding" => ensure!(value == name, "conflicting encodings"),
            "--peak" => config.peak = value.parse()?,
            "--paper" => config.paper = value.parse()?,
            "--roi" => config.roi = Some(coords(value)?),
            "--probe" => config.probes.push(coords(value)?),
            "--max-over" => over = Some(value.parse::<u64>()?),
            "--max-outside" => outside = Some(value.parse::<u64>()?),
            "--max-negative" => negative = Some(value.parse::<u64>()?),
            _ => bail!("unrecognized option {key}"),
        }
    }
    let analysis = hdr::analyze(&load_signal(Path::new(input), encoding)?, config)?;
    analysis.write(out)?;
    let report = &analysis.report;
    let mut failures = vec![];
    for (label, n, limit) in [
        ("invalid samples", report.invalid, Some(0)),
        ("over-peak components (pixels)", report.above_peak_rgb, over),
        (
            "outside Rec.2020",
            report.gamut_709_p3_2020_outside[3],
            outside,
        ),
        ("negative RGB", report.negative, negative),
    ] {
        if let Some(limit) = limit
            && n > limit
        {
            failures.push(format!("{label} = {n} exceeds {limit}"));
        }
    }
    finish(out, report, &failures)
}
fn gi(reference: &str, candidate: &str, out: &Path, args: &[String]) -> Result<bool> {
    let (mut mask, mut previous) = (None, None);
    let (mut rmse, mut leak, mut flicker, mut bias, mut scale) = (None, None, None, None, 0.15);
    for (key, value) in pairs(args)? {
        let limit = || -> Result<f64> {
            let n: f64 = value.parse()?;
            ensure!(n.is_finite() && n >= 0., "invalid threshold");
            Ok(n)
        };
        match key {
            "--mask" => mask = Some(aion_inspect::decode(Path::new(value))?.into_luma8()),
            "--previous" => previous = Some(load_signal(Path::new(value), Encoding::Scene709)?),
            "--max-nrmse" => rmse = Some(limit()?),
            "--max-leak" => leak = Some(limit()?),
            "--max-flicker" => flicker = Some(limit()?),
            "--max-bias" => bias = Some(limit()?),
            "--heat-scale" => scale = limit()?,
            _ => bail!("unrecognized option {key}"),
        }
    }
    let comparison = aion_inspect::gi::compare(
        &load_signal(Path::new(reference), Encoding::Scene709)?,
        &load_signal(Path::new(candidate), Encoding::Scene709)?,
        mask.as_ref(),
        previous.as_ref(),
        scale,
    )?;
    comparison.write(out)?;
    let r = &comparison.report;
    let mut failures = vec![];
    for (label, value, threshold) in [
        ("relative RMSE", r.relative_rmse, rmse),
        ("masked light leak", r.max_leak_y, leak),
        ("temporal RMSE", r.temporal_rmse, flicker),
        ("absolute bias", Some(r.signed_bias_y.abs()), bias),
        ("invalid pixels", Some(r.invalid as f64), Some(0.)),
        ("negative pixels", Some(r.negative as f64), Some(0.)),
    ] {
        if let Some(limit) = threshold {
            match value {
                None => failures.push(format!("{label} requested but unavailable")),
                Some(v) if v > limit => failures.push(format!("{label} = {v} exceeds {limit}")),
                _ => {}
            }
        }
    }
    finish(out, r, &failures)
}
fn lab(out: &Path, args: &[String]) -> Result<bool> {
    let (mut size, mut high, mut low) = (192, 512, 64);
    for (key, value) in pairs(args)? {
        match key {
            "--size" => size = value.parse()?,
            "--reference-spp" => high = value.parse()?,
            "--candidate-spp" => low = value.parse()?,
            _ => bail!("unrecognized option {key}"),
        }
    }
    let r = aion_inspect::scene::lab(out, size, high, low)?;
    let mut failures = Vec::new();
    if r.max_leak_y > 1e-6 || r.injected_leak_y < 0.1 {
        failures.push("sealed light test failed".to_owned());
    }
    if r.max_pq_code_error > 1 || r.over_peak_pixels > 0 {
        failures.push("signal test failed".to_owned());
    }
    finish(out, &r, &failures)
}
fn limit(text: &str) -> Result<f64> {
    let v = text.parse::<f64>()?;
    ensure!(
        v.is_finite() && v >= 0.,
        "expected a finite non-negative threshold"
    );
    Ok(v)
}
fn sequence(out: &Path, args: &[String]) -> Result<bool> {
    let name = pairs(args)?
        .find(|(k, _)| *k == "--encoding")
        .context("declare --encoding explicitly")?
        .1;
    let encoding: Encoding = serde_json::from_value(name.into())?;
    let mut peak = Config::new(encoding).peak;
    let (mut over, mut fall, mut step) = (None, None, None);
    let mut frames = vec![];
    for (k, v) in pairs(args)? {
        match k {
            "--encoding" => ensure!(v == name, "conflicting encodings"),
            "--peak" => peak = limit(v)?,
            "--frame" => frames.push(v),
            "--max-over" => over = Some(v.parse::<u64>()?),
            "--max-frame-average" => fall = Some(limit(v)?),
            "--max-mean-step" => step = Some(limit(v)?),
            _ => bail!("unknown sequence argument {k}"),
        }
    }
    ensure!(
        step.is_none() || frames.len() >= 2,
        "mean step requires at least two frames"
    );
    let mut analyzer = aion_inspect::sequence::Analyzer::new(encoding, peak)?;
    for file in frames {
        analyzer.push(file.to_owned(), &load_signal(Path::new(file), encoding)?)?;
    }
    let (r, heatmap) = analyzer.finish()?;
    std::fs::create_dir_all(out)?;
    heatmap.save(out.join("peak-envelope.png"))?;
    let mut failed = Vec::<String>::new();
    if r.invalid > 0 {
        failed.push("non-finite or invalid signal".into());
    }
    if over.is_some_and(|n| r.over_peak_samples > n) {
        failed.push("peak pixel budget".into());
    }
    if fall.is_some_and(|v| r.max_average_max_rgb.value > v) {
        failed.push("frame average maxRGB budget".into());
    }
    if step.is_some_and(|v| r.largest_mean_y_change.as_ref().unwrap().value > v) {
        failed.push("mean Y change budget".into());
    }
    finish(out, &r, &failed)
}
fn compare(reference: &str, candidate: &str, out: &Path, args: &[String]) -> Result<bool> {
    let (mut color, mut coverage) = (None, None);
    for (k, v) in pairs(args)? {
        match k {
            "--max-p95" => color = Some(limit(v)?),
            "--max-silhouette" => {
                let n = limit(v)?;
                ensure!(n <= 1., "use fraction of silhouette union");
                coverage = Some(n);
            }
            _ => bail!("unknown SDR comparison option {k}"),
        }
    }
    let read = |p: &str| -> Result<image::RgbaImage> {
        let i = aion_inspect::decode(Path::new(p))?;
        ensure!(
            matches!(i.color(), image::ColorType::Rgb8 | image::ColorType::Rgba8),
            "compare accepts 8-bit RGB or RGBA sRGB only"
        );
        if coverage.is_some() {
            ensure!(
                i.color().has_alpha(),
                "silhouette test requires a separate alpha channel"
            );
        }
        Ok(i.into_rgba8())
    };
    let diff = aion_inspect::compare::compare(&read(reference)?, &read(candidate)?)?;
    diff.write(out)?;
    let mut failed = Vec::<String>::new();
    if color.is_some_and(|v| diff.report.p95_de00 > v) {
        failed.push("SDR color budget".into());
    }
    if coverage.is_some_and(|v| diff.report.silhouette_error > v) {
        failed.push("silhouette budget".into());
    }
    finish(out, &diff.report, &failed)
}
fn run() -> Result<bool> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [key] if key == "--help" || key == "-h" => {
            println!("{USAGE}");
            Ok(true)
        }
        [key, out, options @ ..] if key == "sequence" => sequence(Path::new(out), options),
        [key, a, b, out, options @ ..] if key == "compare" => {
            compare(a, b, Path::new(out), options)
        }
        [key, input, out, options @ ..] if key == "hdr" => hdr(input, Path::new(out), options),
        [key, reference, candidate, out, options @ ..] if key == "gi" => {
            gi(reference, candidate, Path::new(out), options)
        }
        [key, out, options @ ..] if key == "lab" => lab(Path::new(out), options),
        _ => bail!("{USAGE}"),
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::from(2)
        }
    }
}
