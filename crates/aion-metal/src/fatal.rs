use crate::device::read_sysctl_string;
use crate::window::{cargo_test_driver, exit_without_handlers, wait_for_exit, watch_exit};
use aion_build::Dev;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAlert, NSAlertSecondButtonReturn, NSAlertStyle, NSApplication, NSApplicationActivationPolicy,
    NSWorkspace,
};
use objc2_foundation::{NSArray, NSString, NSURL};
use std::backtrace::Backtrace;
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::os::unix::fs::{FileExt, FileTypeExt, MetadataExt};
use std::os::unix::process::parent_id;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const MARK: &str = "aionios-fatal 1";
const WATCHER: &str = "AIONIOS_FATAL_WATCHER";
const LAST: &str = "last-run.log";
const PREVIOUS: &str = "previous-run.log";
const REVISION: &str = env!("AIONIOS_ENGINE_REVISION");
const CAP: usize = 256 * 1024;
const HEAD: usize = 4096;
const CUT: usize = 64;
const WORDING: usize = 240;
const PANIC: i32 = 101;
const INTERNAL: &str = "An internal error stopped the game.";
const CLOSE: &str = "Close";
const REVEAL: &str = "Show Log";

#[used]
#[unsafe(link_section = "__DATA,__mod_init_func")]
static START: extern "C" fn() = start;

extern "C" fn start() {
    match std::env::var_os(WATCHER) {
        Some(game) => watch(game),
        None => arm(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stream {
    Kept,
    Discarded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Launch {
    bundled: bool,
    stdout: Stream,
    stderr: Stream,
    driven: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Audience {
    Stderr,
    Log,
    Player,
}

fn audience(launch: Launch) -> Audience {
    if launch.driven || !launch.bundled || launch.stderr == Stream::Kept {
        Audience::Stderr
    } else if launch.stdout == Stream::Kept {
        Audience::Log
    } else {
        Audience::Player
    }
}

fn stream(fd: BorrowedFd<'_>) -> Stream {
    let open = fd
        .try_clone_to_owned()
        .map(File::from)
        .and_then(|f| f.metadata());
    match (open, fs::metadata("/dev/null")) {
        (Ok(open), Ok(null)) if open.file_type().is_char_device() && open.rdev() == null.rdev() => {
            Stream::Discarded
        }
        _ => Stream::Kept,
    }
}

fn bundle(exe: &Path) -> Option<&str> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    if macos.file_name()? != "MacOS" || contents.file_name()? != "Contents" {
        return None;
    }
    contents
        .parent()?
        .file_name()?
        .to_str()?
        .strip_suffix(".app")
        .filter(|name| !name.is_empty())
}

fn driven(dev: Dev, exe: &Path) -> bool {
    !matches!(
        cargo_test_driver(dev, std::env::vars_os(), exe, parent_id()),
        Ok(None)
    )
}

fn launch(exe: &Path) -> Launch {
    Launch {
        bundled: bundle(exe).is_some(),
        stdout: stream(io::stdout().as_fd()),
        stderr: stream(io::stderr().as_fd()),
        driven: aion_build::dev().is_some_and(|dev| driven(dev, exe)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    Exit(i32),
    Signal(i32),
}

impl fmt::Display for Ending {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ending::Exit(code) => write!(f, "exit {code}"),
            Ending::Signal(signal) => write!(f, "signal {signal}"),
        }
    }
}

fn ending(status: i32) -> Ending {
    if libc::WIFSIGNALED(status) {
        Ending::Signal(libc::WTERMSIG(status))
    } else {
        Ending::Exit(libc::WEXITSTATUS(status))
    }
}

struct Logs {
    home: PathBuf,
    dir: PathBuf,
}

impl Logs {
    fn in_home(home: Option<OsString>, app: &str) -> Option<Logs> {
        let home = PathBuf::from(home?);
        home.is_absolute().then(|| Logs {
            dir: home.join("Library/Logs").join(app),
            home,
        })
    }

    fn last(&self) -> PathBuf {
        self.dir.join(LAST)
    }

    fn shown(&self, path: &Path) -> String {
        match path.strip_prefix(&self.home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        }
    }

    fn start(&self, header: &str) -> io::Result<File> {
        fs::create_dir_all(&self.dir)?;
        match fs::rename(self.last(), self.dir.join(PREVIOUS)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let mut log = OpenOptions::new()
            .append(true)
            .create_new(true)
            .open(self.last())?;
        log.write_all(header.as_bytes())?;
        Ok(log)
    }
}

fn utc(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64 + 719_468;
    let rest = seconds % 86_400;
    let era = days / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = (shifted + 2) % 12 + 1;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest / 60 % 60,
        rest % 60
    )
}

fn header(logs: &Logs, app: &str, exe: &Path, started: u64) -> String {
    let build = aion_build::dev().map_or("production", |_| "dev");
    let sysctl = |name| read_sysctl_string(name).unwrap_or_else(|| "unknown".to_string());
    format!(
        "{MARK}\napp: {app}\nexecutable: {}\nbuild: {build}\nengine: {REVISION}\nmachine: {}\nmacos: {}\nstarted: {}\n\n",
        logs.shown(exe),
        sysctl(c"hw.model"),
        sysctl(c"kern.osproductversion"),
        utc(started),
    )
}

fn arm() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(app) = bundle(&exe) else {
        return;
    };
    if audience(launch(&exe)) == Audience::Stderr {
        return;
    }
    let Some(logs) = Logs::in_home(std::env::var_os("HOME"), app) else {
        return;
    };
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let Ok(mut log) = logs.start(&header(&logs, app, &exe, started)) else {
        return;
    };
    if let Err(e) = start_watcher(&exe) {
        let _ = writeln!(log, "{MARK}: no watcher, so no ending follows: {e}");
    }
    if point_stderr_at(&log).is_ok() {
        report_panics_with_backtraces();
    }
}

fn start_watcher(exe: &Path) -> io::Result<()> {
    let (mut ready, signal) = io::pipe()?;
    Command::new(exe)
        .env(WATCHER, std::process::id().to_string())
        .stdin(signal)
        .stderr(Stdio::null())
        .spawn()?;
    ready.read_exact(&mut [0]).map_err(|e| match e.kind() {
        io::ErrorKind::UnexpectedEof => io::Error::other("the watcher ended before it was ready"),
        _ => e,
    })
}

fn point_stderr_at(log: &File) -> io::Result<()> {
    let pointed = unsafe { libc::dup2(log.as_raw_fd(), libc::STDERR_FILENO) };
    if pointed < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn report_panics_with_backtraces() {
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        report(info);
        let _ = writeln!(io::stderr(), "{}", Backtrace::force_capture());
    }));
}

fn watch(game: OsString) -> ! {
    let parent = parent_id();
    if game.to_str().and_then(|pid| pid.parse().ok()) == Some(parent) {
        record(parent);
    }
    exit_without_handlers(0)
}

fn record(game: u32) -> Option<()> {
    let exe = std::env::current_exe().ok()?;
    let app = bundle(&exe)?;
    let audience = audience(launch(&exe));
    if audience == Audience::Stderr {
        return None;
    }
    let logs = Logs::in_home(std::env::var_os("HOME"), app)?;
    let mut log = OpenOptions::new()
        .read(true)
        .append(true)
        .open(logs.last())
        .ok()?;
    let exit = watch_exit(game).ok()?;
    signal_ready().ok()?;
    let ending = ending(wait_for_exit(&exit).ok()?);
    end(&mut log, ending).ok()?;
    if audience == Audience::Player {
        let text = contents(&mut log).unwrap_or_default();
        let path = logs.last();
        if let Some(notice) = notice(app, ending, &text, &logs.shown(&path)) {
            objc2::rc::autoreleasepool(|_| present(&notice, &path));
        }
    }
    Some(())
}

fn contents(log: &mut File) -> io::Result<String> {
    let mut bytes = Vec::new();
    log.seek(SeekFrom::Start(0))?;
    log.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn signal_ready() -> io::Result<()> {
    let ready = io::stdin().as_fd().try_clone_to_owned()?;
    File::from(ready).write_all(b"\n")
}

fn end(log: &mut File, ending: Ending) -> io::Result<()> {
    let mut last = *b"\n";
    if let Some(at) = log.metadata()?.len().checked_sub(1) {
        log.read_exact_at(&mut last, at)?;
    }
    let break_line = if &last == b"\n" { "" } else { "\n" };
    writeln!(log, "{break_line}ended: {ending}")?;
    cap(log)
}

fn cap(log: &mut File) -> io::Result<()> {
    let len = log.metadata()?.len();
    if len <= CAP as u64 {
        return Ok(());
    }
    let mut head = vec![0; HEAD];
    log.read_exact_at(&mut head, 0)?;
    let header = head
        .windows(2)
        .position(|pair| pair == b"\n\n")
        .map_or(0, |at| at + 2);
    let keep = CAP - header - CUT;
    let mut tail = vec![0; keep];
    log.read_exact_at(&mut tail, len - keep as u64)?;
    let line = tail.iter().position(|&b| b == b'\n').map_or(0, |at| at + 1);
    let tail = &tail[line..];
    let cut = len - (header + tail.len()) as u64;
    let marker = format!("[{cut} bytes cut]\n");
    log.set_len(0)?;
    log.write_all(&[&head[..header], marker.as_bytes(), tail].concat())
}

#[derive(Debug, PartialEq, Eq)]
struct Notice {
    title: String,
    body: String,
    close: &'static str,
    reveal: &'static str,
}

fn wording(text: &str) -> String {
    match text.char_indices().nth(WORDING) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}

fn notice(app: &str, ending: Ending, log: &str, shown: &str) -> Option<Notice> {
    let Ending::Exit(code) = ending else {
        return None;
    };
    if code == 0 {
        return None;
    }
    let cause = match code {
        PANIC => None,
        _ => log
            .lines()
            .rev()
            .find_map(|line| line.strip_prefix("Error: "))
            .map(wording),
    };
    Some(Notice {
        title: format!("{app} stopped because of an error"),
        body: format!(
            "{}\n\nThe log is at {shown}.",
            cause.as_deref().unwrap_or(INTERNAL)
        ),
        close: CLOSE,
        reveal: REVEAL,
    })
}

fn alert(mtm: MainThreadMarker, notice: &Notice) -> Retained<NSAlert> {
    let alert = NSAlert::new(mtm);
    alert.setAlertStyle(NSAlertStyle::Critical);
    alert.setMessageText(&NSString::from_str(&notice.title));
    alert.setInformativeText(&NSString::from_str(&notice.body));
    alert.addButtonWithTitle(&NSString::from_str(notice.close));
    alert.addButtonWithTitle(&NSString::from_str(notice.reveal));
    alert
}

fn present(notice: &Notice, log: &Path) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    app.finishLaunching();
    app.activate();
    if alert(mtm, notice).runModal() == NSAlertSecondButtonReturn {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&log.to_string_lossy()));
        NSWorkspace::sharedWorkspace()
            .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
    }
}

pub fn fatal_alert(
    _: Dev,
    mtm: MainThreadMarker,
    app: &str,
    status: i32,
    log: &str,
    shown: &str,
) -> Option<Retained<NSAlert>> {
    notice(app, ending(status), log, shown).map(|notice| alert(mtm, &notice))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aion-fatal-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_an_undriven_bundle_with_discarded_stderr_arms_and_discarded_stdout_alerts() {
        for bundled in [false, true] {
            for stdout in [Stream::Kept, Stream::Discarded] {
                for stderr in [Stream::Kept, Stream::Discarded] {
                    for driven in [false, true] {
                        let launch = Launch {
                            bundled,
                            stdout,
                            stderr,
                            driven,
                        };
                        let want = match (bundled, stderr, driven, stdout) {
                            (true, Stream::Discarded, false, Stream::Discarded) => Audience::Player,
                            (true, Stream::Discarded, false, Stream::Kept) => Audience::Log,
                            _ => Audience::Stderr,
                        };
                        assert_eq!(audience(launch), want, "{launch:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_stream_is_discarded_only_on_the_null_device() {
        let dir = scratch("stream");
        let null = File::open("/dev/null").unwrap();
        let (reader, writer) = io::pipe().unwrap();
        let file = File::create(dir.join("file")).unwrap();
        assert_eq!(stream(null.as_fd()), Stream::Discarded);
        assert_eq!(stream(reader.as_fd()), Stream::Kept);
        assert_eq!(stream(writer.as_fd()), Stream::Kept);
        assert_eq!(stream(file.as_fd()), Stream::Kept);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_bundle_executable_names_its_app() {
        for (exe, app) in [
            ("/Applications/Die.app/Contents/MacOS/die", Some("Die")),
            ("Die.app/Contents/MacOS/die", Some("Die")),
            (
                "/a/Whisker Crackers.app/Contents/MacOS/city",
                Some("Whisker Crackers"),
            ),
            ("/a/.app/Contents/MacOS/die", None),
            ("/a/Die/Contents/MacOS/die", None),
            ("/a/Die.app/Contents/Resources/die", None),
            ("/a/Die.app/Stuff/MacOS/die", None),
            ("/a/Die.app/Contents/MacOS", None),
            ("/a/target/release/die", None),
            ("die", None),
        ] {
            assert_eq!(bundle(Path::new(exe)), app, "{exe}");
        }
    }

    #[test]
    fn the_wait_status_gives_the_ending() {
        for (status, want, line) in [
            (0, Ending::Exit(0), "exit 0"),
            (1 << 8, Ending::Exit(1), "exit 1"),
            (3 << 8, Ending::Exit(3), "exit 3"),
            (101 << 8, Ending::Exit(101), "exit 101"),
            (255 << 8, Ending::Exit(255), "exit 255"),
            (libc::SIGTERM, Ending::Signal(15), "signal 15"),
            (libc::SIGKILL, Ending::Signal(9), "signal 9"),
            (libc::SIGABRT | 0x80, Ending::Signal(6), "signal 6"),
        ] {
            assert_eq!(ending(status), want, "{status}");
            assert_eq!(want.to_string(), line);
        }
    }

    #[test]
    fn only_a_failed_exit_gives_a_notice_and_its_wording_never_decides() {
        let shown = "~/Library/Logs/Die/last-run.log";
        let log = "aionios-fatal 1\napp: Die\n\nError: a stale error\nwarning\nError: could not load assets/missing.png\n\nCaused by:\n    No such file or directory (os error 2)\nended: exit 1\n";
        let body = |cause: &str| format!("{cause}\n\nThe log is at {shown}.");
        for ending in [Ending::Exit(0), Ending::Signal(9), Ending::Signal(11)] {
            assert_eq!(notice("Die", ending, log, shown), None, "{ending}");
        }
        assert_eq!(
            notice("Die", Ending::Exit(1), log, shown),
            Some(Notice {
                title: "Die stopped because of an error".into(),
                body: body("could not load assets/missing.png"),
                close: "Close",
                reveal: "Show Log",
            })
        );
        let internal = notice("Die", Ending::Exit(101), log, shown).unwrap();
        assert_eq!(internal.body, body(INTERNAL));
        let silent = notice(
            "Die",
            Ending::Exit(3),
            "aionios-fatal 1\n\nended: exit 3\n",
            shown,
        );
        assert_eq!(silent.unwrap().body, body(INTERNAL));
        let long = format!("Error: {}\n", "é".repeat(WORDING + 9));
        let cut = notice("Die", Ending::Exit(1), &long, shown).unwrap();
        assert_eq!(cut.body, body(&format!("{}…", "é".repeat(WORDING))));
    }

    #[test]
    fn the_start_time_is_written_in_utc() {
        for (seconds, text) in [
            (0, "1970-01-01T00:00:00Z"),
            (951_782_400, "2000-02-29T00:00:00Z"),
            (1_766_059_199, "2025-12-18T11:59:59Z"),
            (4_107_542_400, "2100-03-01T00:00:00Z"),
        ] {
            assert_eq!(utc(seconds), text);
        }
    }

    #[test]
    fn logs_live_under_an_absolute_home_and_show_it_as_a_tilde() {
        assert!(Logs::in_home(None, "Die").is_none());
        assert!(Logs::in_home(Some("relative".into()), "Die").is_none());
        let logs = Logs::in_home(Some("/Users/p".into()), "Die").unwrap();
        assert_eq!(
            logs.last(),
            Path::new("/Users/p/Library/Logs/Die/last-run.log")
        );
        assert_eq!(logs.shown(&logs.last()), "~/Library/Logs/Die/last-run.log");
        assert_eq!(
            logs.shown(Path::new("/Applications/Die.app")),
            "/Applications/Die.app"
        );
    }

    #[test]
    fn each_start_keeps_the_two_newest_runs_and_an_unwritable_home_refuses() {
        let home = scratch("rotate");
        let logs = Logs::in_home(Some(home.clone().into()), "Die").unwrap();
        for run in ["one\n\n", "two\n\n", "three\n\n"] {
            let mut log = logs.start(run).unwrap();
            writeln!(log, "body of {run}").unwrap();
        }
        let read = |name| fs::read_to_string(logs.dir.join(name)).unwrap();
        assert_eq!(read(LAST), "three\n\nbody of three\n\n\n");
        assert_eq!(read(PREVIOUS), "two\n\nbody of two\n\n\n");
        assert_eq!(fs::read_dir(&logs.dir).unwrap().count(), 2);
        let file = home.join("file");
        fs::write(&file, "").unwrap();
        let blocked = Logs::in_home(Some(file.into()), "Die").unwrap();
        assert!(blocked.start("header\n\n").is_err());
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn an_ending_closes_the_last_line_and_a_long_log_keeps_its_header_and_tail() {
        let home = scratch("cap");
        let path = home.join(LAST);
        let open = || {
            OpenOptions::new()
                .read(true)
                .append(true)
                .open(&path)
                .unwrap()
        };
        let header = "aionios-fatal 1\napp: Die\nstarted: 1970-01-01T00:00:00Z\n\n";
        fs::write(&path, format!("{header}partial")).unwrap();
        end(&mut open(), Ending::Exit(1)).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{header}partial\nended: exit 1\n")
        );
        let lines: String = (0..40_000).map(|n| format!("line {n:06}\n")).collect();
        fs::write(&path, format!("{header}{lines}")).unwrap();
        end(&mut open(), Ending::Signal(9)).unwrap();
        let capped = fs::read_to_string(&path).unwrap();
        assert!(capped.len() <= CAP, "{}", capped.len());
        assert!(capped.len() > CAP - CUT - 32, "{}", capped.len());
        assert!(capped.starts_with(header), "{}", &capped[..200]);
        assert!(capped.ends_with("line 039999\nended: signal 9\n"));
        let rest = &capped[header.len()..];
        let (marker, tail) = rest.split_once('\n').unwrap();
        let kept: usize = tail.len();
        let total = header.len() + lines.len() + "ended: signal 9\n".len();
        assert_eq!(
            marker,
            format!("[{} bytes cut]", total - header.len() - kept)
        );
        assert!(tail.starts_with("line "), "{}", &tail[..20]);
        let mut again = open();
        cap(&mut again).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), capped);
        assert_eq!(contents(&mut again).unwrap(), capped);
        fs::remove_dir_all(&home).unwrap();
    }
}
