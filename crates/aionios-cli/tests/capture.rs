#[path = "capture/orbit.rs"]
mod orbit;
#[path = "support/program.rs"]
mod program;
mod support;

use serde_json::{Value, json};
use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::{env, fs, thread};

const BASIC: [&str; 2] = ["--size", "192x108"];
const MAIN10: [&str; 2] = ["libx265", "hevc_videotoolbox"];

fn ffmpeg_without_main_10() {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    if args.iter().any(|a| a == "-encoders") {
        return println!("libx264 aac");
    }
    let status = Command::new(env::var_os("TEST_FFMPEG").unwrap())
        .args(&args)
        .status()
        .unwrap();
    std::process::exit(status.code().unwrap());
}

fn toolchain() -> Result<PathBuf, String> {
    let listing = Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .output()
        .map_err(|e| format!("cannot run ffmpeg: {e}"))?;
    let listing = String::from_utf8_lossy(&listing.stdout);
    let encoders: Vec<&str> = listing.split_whitespace().collect();
    for needed in ["aac", "libx264"] {
        if !encoders.contains(&needed) {
            return Err(format!("ffmpeg has no {needed} encoder"));
        }
    }
    if !MAIN10.iter().any(|e| encoders.contains(e)) {
        return Err(format!(
            "ffmpeg has none of the Main 10 encoders {MAIN10:?}"
        ));
    }
    Command::new("ffprobe")
        .arg("-version")
        .output()
        .map_err(|e| format!("cannot run ffprobe: {e}"))?;
    let name = format!("ffmpeg{}", env::consts::EXE_SUFFIX);
    Ok(env::split_paths(&env::var_os("PATH").unwrap())
        .map(|dir| dir.join(&name))
        .find(|path| path.is_file())
        .unwrap())
}

struct Job {
    root: PathBuf,
    child: Child,
    stdout: mpsc::Receiver<Vec<u8>>,
    stderr: Arc<Mutex<Vec<u8>>>,
    line: mpsc::Receiver<()>,
    closed: mpsc::Receiver<()>,
    reaped: bool,
}

impl Job {
    fn start(root: &Path, mut cmd: Command) -> Job {
        let mut child = cmd.spawn().unwrap();
        let mut out = child.stdout.take().unwrap();
        let mut err = child.stderr.take().unwrap();
        let (sender, stdout) = mpsc::channel();
        thread::spawn(move || {
            let mut bytes = Vec::new();
            out.read_to_end(&mut bytes).unwrap();
            let _ = sender.send(bytes);
        });
        let stderr = Arc::new(Mutex::new(Vec::new()));
        let (first, line) = mpsc::channel();
        let (done, closed) = mpsc::channel();
        let sink = stderr.clone();
        thread::spawn(move || {
            let mut chunk = [0; 4096];
            loop {
                match err.read(&mut chunk).unwrap() {
                    0 => break,
                    n => {
                        let mut all = sink.lock().unwrap();
                        all.extend_from_slice(&chunk[..n]);
                        if all.contains(&b'\n') {
                            let _ = first.send(());
                        }
                    }
                }
            }
            let _ = done.send(());
        });
        Job {
            root: root.to_owned(),
            child,
            stdout,
            stderr,
            line,
            closed,
            reaped: false,
        }
    }

    fn id(&self) -> Option<String> {
        let bytes = self.stderr.lock().unwrap().clone();
        let text = String::from_utf8_lossy(&bytes);
        let (line, _) = text.split_once('\n')?;
        line.split_whitespace().nth(1).map(str::to_owned)
    }

    fn started(&self) -> String {
        self.line
            .recv()
            .expect("aionios capture closed stderr before it printed a job ID");
        self.id().unwrap()
    }

    fn finish(mut self) -> Output {
        let status = self.child.wait().unwrap();
        self.reaped = true;
        self.closed.recv().unwrap();
        let stdout = self.stdout.recv().unwrap();
        let stderr = self.stderr.lock().unwrap().clone();
        Output {
            status,
            stdout,
            stderr,
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        if self.reaped {
            return;
        }
        let cancelled = self.id().is_some_and(|id| {
            support::aionios(&self.root)
                .args(["capture", "cancel", &id])
                .output()
                .is_ok_and(|out| out.status.success())
        });
        if !cancelled {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

fn probe(args: &[&str]) -> Value {
    let out = Command::new("ffprobe")
        .args(["-v", "error"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "ffprobe {args:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn path(value: &Value) -> PathBuf {
    PathBuf::from(value.as_str().unwrap())
}

fn error(value: &Value) -> &str {
    value["error"].as_str().unwrap()
}

struct Context {
    root: PathBuf,
    config: Value,
    ffmpeg: PathBuf,
    original: Value,
    hdr: Value,
}

impl Context {
    fn module(&mut self) -> &mut Value {
        &mut self.config["modules"]["capture"]
    }

    fn write(&self) {
        fs::write(self.root.join("aionios.json"), self.config.to_string()).unwrap();
    }

    fn command(&self, args: &[&str], fault: &str) -> Command {
        let mut cmd = support::aionios(&self.root);
        cmd.arg("capture")
            .args(args)
            .env("TEST_FAULT", fault)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }

    fn ask_with(&self, cmd: Command, args: &[&str], fault: &str, success: bool) -> Value {
        let out = Job::start(&self.root, cmd).finish();
        assert_eq!(
            out.status.success(),
            success,
            "{args:?} with fault {fault:?}: {}\nstdout: {}\nstderr: {}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        support::json(&out)
    }

    fn ask(&self, args: &[&str], fault: &str, success: bool) -> Value {
        self.ask_with(self.command(args, fault), args, fault, success)
    }

    fn basic(&self, extra: &[&str], fault: &str, success: bool) -> Value {
        self.ask(&[&BASIC[..], extra].concat(), fault, success)
    }
}

fn a_second_project_lists_its_scenes(c: &mut Context) {
    c.module()["adapter"] = json!(support::game_program());
    c.write();
    let list = c.ask(&["list"], "", true);
    assert_eq!(list["scenes"], json!(["orbit", "silent"]));
    assert_eq!(list["color"]["adapterHdr"], true);
}

fn a_manifest_without_hdr_is_rejected(c: &mut Context) {
    c.module().as_object_mut().unwrap().remove("hdr");
    c.write();
    assert!(error(&c.ask(&["list"], "", false)).contains("hdr"));
}

fn an_adapter_declaring_srgb_only_is_listed(c: &mut Context) {
    c.module()["hdr"] = json!(false);
    c.write();
    assert_eq!(c.ask(&["list"], "", true)["color"]["adapterHdr"], false);
}

fn a_take_verifies_and_reviews_its_events(c: &mut Context) {
    c.original = c.basic(&[], "", true);
    assert_eq!(c.original["frames"], 60);
    let parent = c.original["id"].as_str().unwrap();
    let verified = c.ask(&["verify", parent], "", true);
    assert_eq!(verified["media"]["audio"]["samples"], 48000);
    let review = c.ask(&["review", parent, "--event", "Apex"], "", true);
    assert_eq!(review["match"], "bracketed");
    let stills = review["stills"].as_array().unwrap();
    assert_eq!(stills.len(), 2);
    assert!(stills.iter().all(|p| path(p).is_file()));
    let saved: Value = serde_json::from_slice(&fs::read(path(&review["review"])).unwrap()).unwrap();
    assert_eq!(saved["source"], parent);
    let lo = review["sourceFrames"][0].as_u64().unwrap();
    let hi = review["sourceFrames"][1].as_u64().unwrap();
    let clip = review["clip"].as_str().unwrap();
    let streams = probe(&["-count_frames", "-show_streams", "-of", "json", clip]);
    let streams = streams["streams"].as_array().unwrap();
    assert_eq!(streams.len(), 2);
    let read: u64 = streams[0]["nb_read_frames"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(read, hi - lo);
    assert_eq!(streams[1]["duration_ts"], (hi - lo) * 800);
    let second_bell = c.ask(
        &["review", parent, "--event", "Bell", "--occurrence", "2"],
        "",
        true,
    );
    assert_eq!(second_bell["match"], "unavailable");
}

fn a_linked_render_starts_at_a_later_tick(c: &mut Context) {
    let parent = c.original["id"].as_str().unwrap();
    let child = c.ask(
        &["render", parent, "--fps", "30", "--from-tick", "41"],
        "",
        true,
    );
    assert_ne!(child["id"], c.original["id"]);
    assert_eq!(child["frames"], 20);
    let id = child["id"].as_str().unwrap();
    let apex = c.ask(&["review", id, "--event", "Apex"], "", true);
    assert_eq!(apex["frame"]["index"], 12);
    let manifest: Value =
        serde_json::from_slice(&fs::read(path(&child["manifest"])).unwrap()).unwrap();
    assert_eq!(manifest["parent"], parent);
}

fn the_silent_scene_records_one_frame(c: &mut Context) {
    let silent = c.basic(&["--scene", "silent", "--frames", "1"], "", true);
    assert_eq!(silent["frames"], 1);
}

fn stream_faults_fail_without_a_movie(c: &mut Context) {
    for fault in [
        "repeat", "missing", "extra", "size", "digest", "order", "silent",
    ] {
        let failed = c.basic(&[], fault, false);
        assert_eq!(failed["state"], "failed", "{fault}");
        assert!(
            !path(&failed["directory"]).join("movie.mp4").exists(),
            "{fault}"
        );
    }
}

fn an_unverified_outcome_completes_but_fails(c: &mut Context) {
    let outcome = c.basic(&[], "outcome", false);
    assert_eq!(outcome["state"], "complete");
    assert_eq!(outcome["verified"]["gameplay"], false);
}

fn a_running_take_can_be_cancelled(c: &mut Context) {
    let job = Job::start(&c.root, c.command(&BASIC, "hang"));
    let id = job.started();
    assert_eq!(c.ask(&["cancel", &id], "", true)["state"], "cancelling");
    let out = job.finish();
    assert_eq!(support::json(&out)["state"], "cancelled");
    assert_eq!(c.ask(&["wait", &id], "", false)["state"], "cancelled");
}

fn a_dead_take(c: &Context) -> (String, PathBuf) {
    let mut job = Job::start(&c.root, c.command(&BASIC, "hang"));
    let id = job.started();
    job.child.kill().unwrap();
    assert!(!job.finish().status.success());
    let dir = c.root.join("artifacts/captures").join(&id);
    (id, dir)
}

fn a_take_whose_owner_died_is_reported(c: &mut Context) {
    let (id, _) = a_dead_take(c);
    for action in ["wait", "cancel"] {
        let stopped = c.ask(&[action, &id], "", false);
        assert!(
            error(&stopped).contains("owner stopped"),
            "{action}: {stopped}"
        );
    }
    assert_eq!(c.ask(&["status", &id], "", true)["state"], "running");
}

fn running(dir: &Path, status: Value) -> File {
    fs::write(dir.join("status.json"), status.to_string()).unwrap();
    let owner = File::open(dir.join("owner.lock")).unwrap();
    owner.lock().unwrap();
    owner
}

fn cancel_refuses_owner_ids_it_must_not_signal(c: &mut Context) {
    let (id, dir) = a_dead_take(c);
    for pid in [0u64, 1, 4_294_967_295] {
        let owner = running(&dir, json!({"id":id,"state":"running","pid":pid}));
        let mut witness = Command::new("cat")
            .stdin(Stdio::piped())
            .process_group(0)
            .spawn()
            .unwrap();
        let mut cancel = c.command(&["cancel", &id], "");
        cancel.process_group(witness.id() as i32);
        let refused = c.ask_with(cancel, &["cancel", &id], "", false);
        assert_eq!(
            error(&refused),
            format!("{pid} is not a process ID that can be signalled")
        );
        drop(witness.stdin.take());
        assert!(
            witness.wait().unwrap().success(),
            "cancel signalled pid {pid}"
        );
        drop(owner);
    }
}

fn cancel_reports_the_final_status_of_an_owner_that_exited(c: &mut Context) {
    let (id, dir) = a_dead_take(c);
    let owner = running(&dir, json!({"id":id,"state":"running","pid":i32::MAX}));
    let cancel = Job::start(&c.root, c.command(&["cancel", &id], ""));
    cancel
        .line
        .recv()
        .expect("cancel exited without reporting that the owner had exited");
    let last = json!({"ok":true,"id":id,"state":"complete"});
    fs::write(dir.join("status.json"), last.to_string()).unwrap();
    drop(owner);
    let out = cancel.finish();
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{said}");
    assert_eq!(support::json(&out), last);
    assert_eq!(
        said,
        format!(
            "capture owner {} has exited. Reading its final status\n",
            i32::MAX
        )
    );
}

fn damaged_artifacts_are_refused(c: &mut Context) {
    let parent = c.original["id"].as_str().unwrap();
    let manifest = path(&c.original["manifest"]);
    let good = fs::read(&manifest).unwrap();
    let mut bad: Value = serde_json::from_slice(&good).unwrap();
    bad["checks"]["digest"] = json!("wrong");
    fs::write(&manifest, bad.to_string()).unwrap();
    assert!(error(&c.ask(&["render", parent], "", false)).contains("parent end"));
    fs::write(&manifest, good).unwrap();
    fs::write(path(&c.original["movie"]), b"corrupt").unwrap();
    assert!(error(&c.ask(&["verify", parent], "", false)).contains("changed"));
}

fn invalid_requests_are_refused(c: &mut Context) {
    let calls = support::calls(&c.root);
    let odd = c.ask(&["--size", "191x108"], "", false);
    assert!(error(&odd).contains("use even dimensions"), "{odd}");
    assert_eq!(support::calls(&c.root), calls);
    let rate = c.ask(&["--fps", "59"], "", false);
    assert!(
        error(&rate).contains("fps must divide 120 Hz exactly"),
        "{rate}"
    );
    let escape = c.ask(&["review", "../escape", "--event", "Apex"], "", false);
    assert!(error(&escape).contains("invalid capture ID"));
}

fn an_srgb_only_adapter_records_srgb_with_a_reason(c: &mut Context) {
    assert_eq!(c.original["output"]["signal"], "srgb");
    assert!(!c.original["output"]["reason"].as_str().unwrap().is_empty());
    let refused = c.basic(&["--color", "hdr"], "", false);
    assert!(error(&refused).contains("HDR required"));
}

fn a_toolchain_without_main_10_falls_back_to_srgb(c: &mut Context) {
    c.module()["hdr"] = json!(true);
    c.write();
    program::install(&c.root, "ffmpeg");
    let search = program::search_path_with(&c.root);
    let without = |extra: &[&str], success: bool| {
        let args = [&BASIC[..], extra].concat();
        let mut cmd = c.command(&args, "");
        cmd.env("TEST_FFMPEG", &c.ffmpeg).env("PATH", &search);
        c.ask_with(cmd, &args, "", success)
    };
    let fallback = without(&["--frames", "2"], true);
    assert_eq!(fallback["output"]["signal"], "srgb");
    assert_eq!(fallback["output"]["reason"], "no Main 10 encoder available");
    let refused = without(&["--color", "hdr"], false);
    assert!(error(&refused).contains("no Main 10 encoder"));
}

fn an_hdr_ramp_is_measured(c: &mut Context) {
    c.hdr = c.basic(&[], "ramp", true);
    assert_eq!(c.hdr["output"]["signal"], "pq2020", "{}", c.hdr);
    let max_cll = c.hdr["maxCll"].as_f64().unwrap();
    let max_fall = c.hdr["maxFall"].as_f64().unwrap();
    assert!((960. ..=1040.).contains(&max_cll), "{max_cll}");
    assert!((315. ..=340.).contains(&max_fall), "{max_fall}");
    assert!(path(&c.hdr["heatmap"]).is_file());
    let id = c.hdr["id"].as_str().unwrap();
    let stats = c.ask(&["verify", id], "", true)["media"]["luminance"].clone();
    let saved: Value =
        serde_json::from_slice(&fs::read(path(&c.hdr["luminance"])).unwrap()).unwrap();
    assert_eq!(stats, saved);
    let pixels = stats["pixels"].as_f64().unwrap();
    assert!(stats["aboveWhite"].as_f64().unwrap() > pixels * 0.23);
    let histogram: f64 = stats["histogramY"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_f64().unwrap())
        .sum();
    assert_eq!(histogram, pixels);
    let cut = c.ask(&["review", id, "--event", "Apex"], "", true);
    let info = probe(&[
        "-show_streams",
        "-of",
        "json",
        cut["clip"].as_str().unwrap(),
    ]);
    assert_eq!(info["streams"][0]["color_transfer"], "smpte2084");
}

fn color_requests_and_hdr_faults(c: &mut Context) {
    let sdr = c.basic(&["--color", "sdr"], "", true);
    assert_eq!(sdr["output"]["signal"], "srgb");
    let unsupported = c.basic(&[], "unsupported", true);
    assert_eq!(
        unsupported["output"]["reason"],
        "float attachment unavailable"
    );
    let required = c.basic(&["--color", "hdr"], "unsupported", false);
    assert_eq!(required["state"], "failed");
    assert_eq!(c.basic(&[], "signal", false)["state"], "failed");
    assert!(error(&c.basic(&[], "format", false)).contains("P010"));
    let one = c.basic(&["--color", "hdr", "--frames", "1"], "", true);
    assert_eq!(one["output"]["signal"], "pq2020");
    c.basic(&["--color", "unsupported"], "", false);
    assert_eq!(c.basic(&[], "missing", false)["state"], "failed");
}

fn a_damaged_heatmap_is_refused(c: &mut Context) {
    fs::write(path(&c.hdr["heatmap"]), b"corrupt").unwrap();
    let id = c.hdr["id"].as_str().unwrap();
    assert!(error(&c.ask(&["verify", id], "", false)).contains("heatmap.png"));
}

fn live_hdr_keeps_every_picture_and_its_timestamps(c: &mut Context) {
    c.module()["live"] = json!(true);
    c.write();
    let live = ["--scene", "silent", "--color", "hdr", "--mode", "live"];
    let movie = c.basic(&live, "live", true);
    assert_eq!(movie["frames"], 6);
    c.ask(&["verify", movie["id"].as_str().unwrap()], "", true);
    let raw = Command::new("ffmpeg")
        .args(["-v", "error", "-i", movie["movie"].as_str().unwrap()])
        .args(["-f", "rawvideo", "-pix_fmt", "yuv420p10le"])
        .args(["-fps_mode", "passthrough", "pipe:1"])
        .output()
        .unwrap();
    assert!(raw.status.success());
    let stride = 192 * 108 * 3;
    assert_eq!(raw.stdout.len(), 6 * stride);
    for (i, code) in [573, 509, 723, 425, 313, 620].into_iter().enumerate() {
        let at = i * stride;
        let first = u16::from_le_bytes([raw.stdout[at], raw.stdout[at + 1]]);
        assert!(first.abs_diff(code) <= 4, "picture {i}: {first} vs {code}");
    }
    let bad = c.basic(&live, "bad-pts", false);
    assert!(error(&bad).contains("timestamps disagree"));
}

fn main() {
    if program::invoked_as("ffmpeg") {
        return ffmpeg_without_main_10();
    }
    if support::fake_game().is_some() {
        return orbit::adapter();
    }
    let required = support::required();
    if !cfg!(feature = "capture") {
        return support::skip(
            required,
            "capture CLI test",
            "aionios was built without the capture feature",
        );
    }
    let ffmpeg = match toolchain() {
        Ok(ffmpeg) => ffmpeg,
        Err(reason) => return support::skip(required, "capture CLI test", &reason),
    };
    let mut context = Context {
        root: support::scratch("capture with spaces"),
        config: serde_json::from_str(include_str!("capture/aionios.json")).unwrap(),
        ffmpeg,
        original: Value::Null,
        hdr: Value::Null,
    };
    support::steps!(
        "capture",
        &mut context,
        [
            a_second_project_lists_its_scenes,
            a_manifest_without_hdr_is_rejected,
            an_adapter_declaring_srgb_only_is_listed,
            a_take_verifies_and_reviews_its_events,
            a_linked_render_starts_at_a_later_tick,
            the_silent_scene_records_one_frame,
            stream_faults_fail_without_a_movie,
            an_unverified_outcome_completes_but_fails,
            a_running_take_can_be_cancelled,
            a_take_whose_owner_died_is_reported,
            cancel_refuses_owner_ids_it_must_not_signal,
            cancel_reports_the_final_status_of_an_owner_that_exited,
            damaged_artifacts_are_refused,
            invalid_requests_are_refused,
            an_srgb_only_adapter_records_srgb_with_a_reason,
            a_toolchain_without_main_10_falls_back_to_srgb,
            an_hdr_ramp_is_measured,
            color_requests_and_hdr_faults,
            a_damaged_heatmap_is_refused,
            live_hdr_keeps_every_picture_and_its_timestamps,
        ]
    );
    fs::remove_dir_all(&context.root).unwrap();
}
