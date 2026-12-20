#[path = "capture/orbit.rs"]
mod orbit;
#[path = "support/program.rs"]
mod program;
mod support;

use serde_json::{Value, json};
use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Write};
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
    Command::new("mediainfo")
        .arg("--Version")
        .output()
        .map_err(|e| format!("cannot run MediaInfo: {e}"))?;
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
        &mut self.config["modules"]["player"]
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

fn a_single_player_lists_all_scenes(c: &mut Context) {
    c.module()["command"] = json!(support::game_program());
    c.write();
    let list = c.ask(&["list"], "", true);
    let names: Vec<_> = list["scenes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["orbit", "silent", "lab/orbit"]);
    assert_eq!(list["defaultScene"], "orbit");
    assert_eq!(list["color"]["default"], "hdr");
    assert_eq!(list["color"]["hdr"]["available"], true, "{list}");
    assert!(list["color"]["hdr"]["encoder"].is_string());
    assert_eq!(
        list["color"]["sdr"],
        json!({"available":true,"encoder":"libx264"})
    );
    assert_eq!(list["scenes"][2]["demoTicks"], Value::Null);
    let scenes = support::aionios(&c.root)
        .args(["scenes", "--json"])
        .output()
        .unwrap();
    assert!(scenes.status.success());
    let inventory = support::json(&scenes);
    assert_eq!(inventory["scenes"][2]["identity"]["scene"], "lab/orbit");
}

fn drive_seals_the_same_scene_after_a_failed_switch_and_applies_timing_and_view_edits(
    c: &mut Context,
) {
    let mut child = c
        .command(&["record", "--scene", "lab/orbit", "--drive"], "")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let requests = [
        json!({"op":"seal"}),
        json!({"op":"speed","rate":"1/2"}),
        json!({"op":"camera","zoom":0.0}),
        json!({"op":"camera","center":[0.25,0.0],"zoom":2.0}),
        json!({"op":"hud","visible":false}),
        json!({"op":"advance","maxTicks":12,"event":"Apex"}),
        json!({"op":"switch","scene":"missing"}),
        json!({"op":"state"}),
        json!({"op":"switch","scene":"silent"}),
        json!({"op":"advance","ticks":10}),
        json!({"op":"seal","out":"aionios.json"}),
        json!({"op":"seal","out":"retrieved.aion"}),
    ];
    for (i, request) in requests.iter().enumerate() {
        if i == 7 {
            writeln!(input, "malformed").unwrap();
        }
        writeln!(input, "{request}").unwrap();
    }
    drop(input);
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut replies: Vec<Value> = String::from_utf8(result.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.remove(7)["ok"], false);
    assert_eq!(replies.len(), requests.len());
    for (index, reply) in replies.iter().enumerate() {
        assert_eq!(reply["ok"], !matches!(index, 0 | 2 | 6 | 10), "{reply}");
    }
    assert_eq!(replies[5]["tick"], 10);
    assert_eq!(replies[5]["reached"], true);
    assert_eq!(replies[5]["digest"], replies[7]["digest"]);
    assert_eq!(replies[8]["tick"], 0);
    assert!(error(&replies[10]).contains("already exists"));
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(c.root.join("aionios.json")).unwrap()).unwrap(),
        c.config
    );
    let sealed = &replies[11];
    assert_eq!(path(&sealed["take"]).file_name().unwrap(), "retrieved.aion");
    assert_eq!(sealed["scenes"], json!(["lab/orbit", "silent"]));
    let path = sealed["take"].as_str().unwrap();
    let film = c.ask(
        &["render", path, "--size", "192x108", "--fps", "60"],
        "",
        true,
    );
    assert_eq!(film["frames"], 15);
    assert_eq!(film["audio"]["samples"], 12000);
    let event = c.ask(&["review", path, "--event", "Apex"], "", true);
    assert_eq!(event["digest"], replies[5]["digest"]);
    let check = c.ask(&["verify", path], "", true);
    assert_eq!(check["segments"][1]["digest"], replies[9]["digest"]);
    let plain = c.ask(
        &["record", "--scene", "lab/orbit", "--ticks", "10"],
        "",
        true,
    );
    let original = c.ask(
        &["review", plain["take"].as_str().unwrap(), "--event", "Apex"],
        "",
        true,
    );
    assert_ne!(
        fs::read(event["still"].as_str().unwrap()).unwrap(),
        fs::read(original["still"].as_str().unwrap()).unwrap()
    );
}

fn an_unscripted_scene_accepts_commands_and_seeks(c: &mut Context) {
    let refusal = c.ask(&["--scene", "lab/orbit"], "", false);
    assert!(error(&refusal).contains("no demo"));
    let input = c.root.join("pilot.json");
    fs::write(
        &input,
        r#"{"ticks":1300,"batches":[{"tick":1,"commands":[5]},{"tick":860,"commands":[-2]}]}"#,
    )
    .unwrap();
    let recorded = c.ask(
        &[
            "record",
            "--scene",
            "lab/orbit",
            "--input",
            input.to_str().unwrap(),
        ],
        "",
        true,
    );
    let take = recorded["take"].as_str().unwrap();
    assert_eq!(recorded["state"], "sealed");
    let verified = c.ask(&["verify", take], "", true);
    assert_eq!(verified["state"], "verified");
    let seek = c.ask(&["verify", take, "--tick", "1217"], "", true);
    assert_eq!(seek["state"], json!([1217, 3]));
    assert!(seek["checkpoint"].as_u64().unwrap() > 0);
    let review = c.ask(&["review", take, "--event", "Apex"], "", true);
    assert_eq!(review["tick"], 10);
    assert!(path(&review["still"]).is_file());
    let movie = c.ask(
        &[
            "render",
            take,
            "--fps",
            "24000/1001",
            "--size",
            "192x108",
            "--duration",
            "500ms",
        ],
        "",
        true,
    );
    assert_eq!(movie["frames"], 12);
    assert_eq!(movie["audio"]["samples"], 24000);
    assert_eq!(movie["sampling"]["interpolated"], 11);
    assert_eq!(movie["roundedUp"], true);
    let streams = probe(&[
        "-show_streams",
        "-of",
        "json",
        movie["movie"].as_str().unwrap(),
    ]);
    assert_eq!(streams["streams"][0]["duration"], "0.500000");
    let portable = c.root.join("copy.mp4");
    fs::copy(path(&movie["movie"]), &portable).unwrap();
    let external = c.ask(
        &["verify", portable.to_str().unwrap(), "--color", "hdr"],
        "",
        true,
    );
    assert_eq!(external["signalValid"], true);
    assert_eq!(external["sourceMatched"], Value::Null);
    assert_eq!(
        fs::read(take).unwrap(),
        fs::read(path(&movie["take"])).unwrap()
    );
}

fn a_take_verifies_and_reviews_its_events(c: &mut Context) {
    c.original = c.basic(&[], "", true);
    assert_eq!(c.original["frames"], 60);
    let parent = c.original["id"].as_str().unwrap();
    let verified = c.ask(&["verify", parent], "", true);
    assert_eq!(verified["media"]["audio"]["samples"], 48000);
    assert_eq!(c.original["audio"], verified["media"]["audio"]);
    assert_eq!(c.original["audio"]["hasSignal"], true);
    assert!(c.original["audio"]["decodedPeak"].as_f64().unwrap() > 0.);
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
    assert_eq!(silent["audio"]["hasSignal"], false);
    assert_eq!(silent["audio"]["decodedPeak"], 0.);
}

fn appearance_changes_require_explicit_restyling(c: &mut Context) {
    let take = c.original["take"].as_str().unwrap();
    let verify = c.ask(&["verify", take], "paint", true);
    assert_eq!(verify["segments"][0]["appearanceMatched"], false);
    let args = ["render", take, "--size", "192x108", "--frames", "2"];
    let failed = c.ask(&args, "paint", false);
    assert_eq!(failed["state"], "failed");
    assert!(error(&failed).contains("appearance changed"));
    assert!(path(&failed["take"]).is_file());
    assert!(!path(&failed["directory"]).join("movie.mp4").exists());
    let changed = c.ask(&[&args[..], &["--restyle"]].concat(), "paint", true);
    assert_eq!(changed["frames"], 2);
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
    assert_eq!(support::calls(&c.root), calls + 1);
    let rate = c.ask(&["--fps", "0/1"], "", false);
    assert!(error(&rate).contains("positive"), "{rate}");
    let escape = c.ask(&["review", "../escape", "--event", "Apex"], "", false);
    assert!(error(&escape).contains("invalid capture ID"));
    let fractional = c.basic(&["--fps", "59", "--frames", "2", "--exact"], "", false);
    assert!(error(&fractional).contains("exact"));
    let no_draws = c.ask(
        &[
            "render",
            c.original["take"].as_str().unwrap(),
            "--timing",
            "observed",
        ],
        "",
        false,
    );
    assert!(error(&no_draws).contains("draw timing"));
}

fn unavailable_main_10_requires_explicit_sdr(c: &mut Context) {
    program::install(&c.root, "ffmpeg");
    let search = program::search_path_with(&c.root);
    let without = |extra: &[&str], success: bool| {
        let args = [&BASIC[..], extra].concat();
        let mut cmd = c.command(&args, "");
        cmd.env("TEST_FFMPEG", &c.ffmpeg).env("PATH", &search);
        c.ask_with(cmd, &args, "", success)
    };
    let mut cmd = c.command(&["list"], "");
    cmd.env("TEST_FFMPEG", &c.ffmpeg).env("PATH", &search);
    let list = c.ask_with(cmd, &["list"], "", true);
    assert_eq!(list["color"]["hdr"]["available"], false);
    assert!(
        list["color"]["hdr"]["reason"]
            .as_str()
            .unwrap()
            .contains("Main 10")
    );
    assert_eq!(list["color"]["sdr"]["available"], true);
    for profile in ["draft", "share", "master"] {
        let refused = without(&["--profile", profile, "--frames", "1"], false);
        assert!(error(&refused).contains("Main 10 encoder"));
    }
    let sdr = without(&["--color", "sdr", "--frames", "2"], true);
    assert_eq!(sdr["output"]["signal"], "srgb");
}

fn an_hdr_ramp_is_measured(c: &mut Context) {
    c.hdr = c.basic(&["--fit", "reframe"], "ramp", true);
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

fn color_requests_and_unknown_outcomes(c: &mut Context) {
    let sdr = c.basic(&["--color", "sdr", "--frames", "3"], "unknown", true);
    assert_eq!(sdr["output"]["signal"], "srgb");
    assert_eq!(sdr["verified"]["gameplay"], Value::Null);
    let movie = path(&sdr["movie"]);
    let loose = c.root.join("delivery.mp4");
    fs::copy(&movie, &loose).unwrap();
    let refusal = c.ask(
        &["verify", loose.to_str().unwrap(), "--color", "hdr"],
        "",
        false,
    );
    assert!(error(&refusal).contains("found sdr with transfer iec61966-2-1"));
    assert_eq!(fs::read(loose).unwrap(), fs::read(movie).unwrap());
    let one = c.basic(&["--color", "hdr", "--frames", "1"], "", true);
    assert_eq!(one["output"]["signal"], "pq2020");
    assert_eq!(one["signalValid"], true);
    assert_eq!(one["sourceMatched"], true);
    c.basic(&["--color", "unsupported"], "", false);
}

fn a_damaged_heatmap_is_refused(c: &mut Context) {
    fs::write(path(&c.hdr["heatmap"]), b"corrupt").unwrap();
    let id = c.hdr["id"].as_str().unwrap();
    assert!(error(&c.ask(&["verify", id], "", false)).contains("heatmap.png"));
}

fn a_fifteen_fps_preview_can_export_at_sixty(c: &mut Context) {
    let record = c.ask(&["record", "--preview-fps", "15"], "", true);
    let preview = &record["preview"];
    assert_eq!(preview["frames"], 15);
    assert_eq!(preview["fps"], 15);
    assert_eq!(preview["size"], json!([640, 360]));
    assert!(path(&preview["still"]).is_file());
    let path = record["take"].as_str().unwrap();
    assert_eq!(
        record["next"],
        format!("aionios capture render '{path}' --fps 15 --size 640x360")
    );
    let clip = c.ask(
        &["render", path, "--fps", "15", "--size", "640x360"],
        "",
        true,
    );
    assert_eq!(clip["frames"], preview["frames"]);
    assert_eq!(clip["size"], preview["size"]);
    assert_eq!(clip["fps"], preview["fps"]);
    let movie = c.ask(
        &["render", path, "--size", "192x108", "--fps", "60"],
        "",
        true,
    );
    assert_eq!(movie["frames"], 60);
    assert_eq!(movie["sampling"]["exact"], 60);
    assert_eq!(movie["sourceMatched"], true);
    let observed = c.ask(
        &["render", path, "--size", "192x108", "--timing", "observed"],
        "",
        true,
    );
    assert_eq!(observed["frames"], 15);
    c.ask(&["verify", observed["id"].as_str().unwrap()], "", true);
}

fn main() {
    if program::invoked_as("ffmpeg") {
        return ffmpeg_without_main_10();
    }
    if let Some(args) = support::fake_game() {
        return orbit::play(args);
    }
    let required = support::required();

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
            a_single_player_lists_all_scenes,
            an_unscripted_scene_accepts_commands_and_seeks,
            drive_seals_the_same_scene_after_a_failed_switch_and_applies_timing_and_view_edits,
            a_take_verifies_and_reviews_its_events,
            a_linked_render_starts_at_a_later_tick,
            the_silent_scene_records_one_frame,
            appearance_changes_require_explicit_restyling,
            an_unverified_outcome_completes_but_fails,
            a_running_take_can_be_cancelled,
            a_take_whose_owner_died_is_reported,
            cancel_refuses_owner_ids_it_must_not_signal,
            cancel_reports_the_final_status_of_an_owner_that_exited,
            invalid_requests_are_refused,
            unavailable_main_10_requires_explicit_sdr,
            an_hdr_ramp_is_measured,
            color_requests_and_unknown_outcomes,
            a_damaged_heatmap_is_refused,
            a_fifteen_fps_preview_can_export_at_sixty,
            damaged_artifacts_are_refused,
        ]
    );
    fs::remove_dir_all(&context.root).unwrap();
}
