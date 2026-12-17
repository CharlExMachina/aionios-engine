use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

fn inspect(args: &[&str]) -> i32 {
    let out = Command::new(env!("CARGO_BIN_EXE_aion-inspect"))
        .args(args)
        .output()
        .unwrap();
    out.status.code().unwrap()
}

fn lab() -> &'static Path {
    static LAB: OnceLock<PathBuf> = OnceLock::new();
    LAB.get_or_init(|| {
        let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lighting");
        if out.exists() {
            std::fs::remove_dir_all(&out).unwrap();
        }
        let dir = out.to_str().unwrap();
        let lab = [
            "lab",
            dir,
            "--size",
            "160",
            "--reference-spp",
            "1024",
            "--candidate-spp",
            "128",
        ];
        assert_eq!(inspect(&lab), 0, "the lighting lab failed");
        out
    })
}

fn at(name: &str) -> String {
    lab().join(name).to_str().unwrap().to_owned()
}

fn rejected(args: &[&str]) {
    let code = inspect(args);
    assert_ne!(code, 0, "inspection accepted an injected fault: {args:?}");
    assert_eq!(
        code, 1,
        "tool failed before inspecting the pixels: {args:?}"
    );
}

#[test]
fn valid_captures_pass() {
    let display = at("display-2020.exr");
    let checks: [&[&str]; 4] = [
        &[
            "hdr",
            &display,
            &at("display"),
            "--encoding",
            "linear2020",
            "--max-over",
            "0",
            "--max-negative",
            "0",
        ],
        &[
            "sequence",
            &at("stable"),
            "--encoding",
            "linear2020",
            "--frame",
            &display,
            "--frame",
            &display,
            "--max-over",
            "0",
            "--max-mean-step",
            "0",
        ],
        &[
            "compare",
            &at("beauty.png"),
            &at("beauty.png"),
            &at("identity"),
            "--max-p95",
            "0",
        ],
        &[
            "gi",
            &at("indirect.exr"),
            &at("candidate.exr"),
            &at("match"),
            "--mask",
            &at("guard.png"),
            "--previous",
            &at("previous.exr"),
            "--max-nrmse",
            "0.09",
            "--max-flicker",
            "0.012",
            "--max-leak",
            "0.000001",
        ],
    ];
    for args in checks {
        assert_eq!(inspect(args), 0, "{args:?}");
    }
}

#[test]
fn a_single_over_peak_pixel_is_rejected() {
    rejected(&[
        "hdr",
        &at("over-peak.exr"),
        &at("rejected-peak"),
        "--encoding",
        "linear2020",
        "--max-over",
        "0",
    ]);
}

#[test]
fn a_flash_in_a_sequence_is_rejected() {
    rejected(&[
        "sequence",
        &at("rejected-flash"),
        "--encoding",
        "linear2020",
        "--frame",
        &at("display-2020.exr"),
        "--frame",
        &at("over-peak.exr"),
        "--max-over",
        "0",
    ]);
}

#[test]
fn a_color_change_is_rejected() {
    rejected(&[
        "compare",
        &at("beauty.png"),
        &at("albedo.png"),
        &at("rejected-color"),
        "--max-p95",
        "2",
    ]);
}

#[test]
fn an_sdr_screenshot_labeled_linear_hdr_is_bad_input() {
    let args = [
        "hdr",
        &at("beauty.png"),
        &at("invalid-signal"),
        "--encoding",
        "linear2020",
    ];
    let code = inspect(&args);
    assert_ne!(code, 0, "SDR screenshot was accepted as linear HDR");
    assert_eq!(code, 2, "expected bad input, not a quality verdict");
}

#[test]
fn an_injected_light_leak_is_rejected() {
    rejected(&[
        "gi",
        &at("indirect.exr"),
        &at("leak.exr"),
        &at("rejected-leak"),
        "--mask",
        &at("guard.png"),
        "--max-leak",
        "0.000001",
    ]);
}
