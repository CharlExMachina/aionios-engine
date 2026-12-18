use crate::device::read_sysctl_string;
use crate::window::{cargo_test_driver, exit_without_handlers, wait_for_exit, watch_exit};
use aion_build::Dev;
use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAlert, NSAlertSecondButtonReturn, NSAlertStyle, NSApplication, NSApplicationActivationPolicy,
    NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration,
};
use objc2_core_foundation::{CFString, CFUserNotification, kCFUserNotificationStopAlertLevel};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSString, NSURL};
use std::backtrace::Backtrace;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, PipeReader, Read, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileExt, FileTypeExt, MetadataExt, OpenOptionsExt};
use std::os::unix::process::{CommandExt, parent_id};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};

const MARK: &str = "aionios-fatal 1";
const WATCHER: &str = "AIONIOS_FATAL_WATCHER";
const LOG: &str = "AIONIOS_FATAL_LOG";
const ALERT: &str = "AIONIOS_FATAL_ALERT";
const CLAIM: &str = "aionios-fatal-alert 1";
const CLAIMED: &str = "aionios-alert-";
const STAGED: &str = "aionios-notice-";
const NOTICE_TITLE: &str = "AIONIOS_FATAL_NOTICE_TITLE";
const NOTICE_TEXT: &str = "AIONIOS_FATAL_NOTICE_TEXT";
const NOTICE_LOG: &str = "AIONIOS_FATAL_NOTICE_LOG";
const APPLET_READS: &[&str] = &[
    "set logPath to do shell script \"printf %s \\\"$AIONIOS_FATAL_NOTICE_LOG\\\"\" without altering line endings",
    "set alertTitle to do shell script \"printf %s \\\"$AIONIOS_FATAL_NOTICE_TITLE\\\"\" without altering line endings",
    "set alertText to do shell script \"printf %s \\\"$AIONIOS_FATAL_NOTICE_TEXT\\\"\" without altering line endings",
];
const APPLET_SHOWS: &[&str] = &[
    "set choices to {\"Close\"}",
    "if logPath is not \"\" then set choices to {\"Show Log\", \"Close\"}",
    "set answer to display alert alertTitle message alertText as critical buttons choices default button \"Close\"",
    "if button returned of answer is \"Show Log\" then",
    "try",
    "do shell script \"open -R \" & quoted form of logPath",
    "end try",
    "end if",
    "set here to POSIX path of (path to me)",
    "try",
    "do shell script \"cd \" & quoted form of here & \"/.. && rm -rf \" & quoted form of here & \" && rmdir \\\"$PWD\\\"\"",
    "end try",
];
const RUN: &str = "run-";
const SUFFIX: &str = ".log";
const KEPT: usize = 5;
const REVISION: &str = env!("AIONIOS_ENGINE_REVISION");
const CAP: usize = 256 * 1024;
const HEAD: usize = 4096;
const CUT: usize = 64;
const WORDING: usize = 240;
const PANIC: i32 = 101;
const INTERNAL: &str = "An internal error stopped the game.";
const UNSAVED: &str = "The log could not be saved.";
const CLOSE: &str = "Close";
const REVEAL: &str = "Show Log";

#[used]
#[unsafe(link_section = "__DATA,__mod_init_func")]
static START: extern "C" fn() = start;

extern "C" fn start() {
    if let Some(claim) = std::env::var_os(ALERT) {
        forget(ALERT);
        if let Some(notice) = claimed(Path::new(&claim)) {
            show_the_handed_alert(notice);
            exit_without_handlers(0)
        }
    }
    match std::env::var_os(WATCHER) {
        None => arm(),
        Some(marker) => match role(&marker, pipe_of(io::stdin().as_fd())) {
            Role::Watcher(game, audience) => {
                record(game, audience);
                exit_without_handlers(0)
            }
            Role::Stale => {
                forget(WATCHER);
                arm();
            }
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stream {
    Discarded,
    Read,
    Kept,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Launch {
    bundled: bool,
    described: bool,
    stderr: Stream,
    driven: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Audience {
    Stderr,
    Log,
    Player,
    Launcher,
}

impl Audience {
    fn name(self) -> &'static str {
        match self {
            Audience::Stderr => "stderr",
            Audience::Log => "log",
            Audience::Player => "player",
            Audience::Launcher => "launcher",
        }
    }

    fn named(name: &str) -> Option<Audience> {
        [Audience::Log, Audience::Player, Audience::Launcher]
            .into_iter()
            .find(|audience| audience.name() == name)
    }
}

fn audience(launch: Launch) -> Audience {
    if launch.driven || !launch.bundled {
        return Audience::Stderr;
    }
    match (launch.stderr, launch.described) {
        (Stream::Discarded, true) => Audience::Player,
        (Stream::Discarded, false) => Audience::Log,
        (Stream::Read, true) => Audience::Launcher,
        _ => Audience::Stderr,
    }
}

fn logged(audience: Audience) -> bool {
    audience != Audience::Stderr
}

fn watched(audience: Audience, logged: bool) -> bool {
    match audience {
        Audience::Stderr => false,
        Audience::Log => logged,
        Audience::Player | Audience::Launcher => true,
    }
}

fn alerts(audience: Audience) -> bool {
    matches!(audience, Audience::Player | Audience::Launcher)
}

fn shares_stdout(audience: Audience) -> bool {
    audience == Audience::Log
}

fn redirects_stderr(audience: Audience) -> bool {
    matches!(audience, Audience::Log | Audience::Player)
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
        (Ok(open), _) if open.file_type().is_fifo() || open.file_type().is_socket() => Stream::Read,
        _ => Stream::Kept,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Watcher(u32, Audience),
    Stale,
}

fn marker(game: u32, pipe: u64, audience: Audience) -> String {
    format!("{game}:{pipe}:{}", audience.name())
}

fn role(marker: &OsStr, stdin: Option<u64>) -> Role {
    let fields = marker.to_str().and_then(|text| {
        let mut parts = text.split(':');
        let game = parts.next()?.parse::<u32>().ok()?;
        let pipe = parts.next()?.parse::<u64>().ok()?;
        let audience = Audience::named(parts.next()?)?;
        parts.next().is_none().then_some((game, pipe, audience))
    });
    match fields {
        Some((game, pipe, audience)) if stdin == Some(pipe) => Role::Watcher(game, audience),
        _ => Role::Stale,
    }
}

fn pipe_of(fd: BorrowedFd<'_>) -> Option<u64> {
    let found = File::from(fd.try_clone_to_owned().ok()?).metadata().ok()?;
    found.file_type().is_fifo().then(|| found.ino())
}

fn forget(name: &str) {
    unsafe { std::env::remove_var(name) };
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

fn located(exe: &Path) -> Option<(PathBuf, String)> {
    let bundled = |path: PathBuf| {
        let app = bundle(&path)?.to_string();
        Some((path, app))
    };
    bundled(exe.to_path_buf())
        .or_else(|| bundled(exe.parent()?.canonicalize().ok()?.join(exe.file_name()?)))
        .or_else(|| bundled(exe.canonicalize().ok()?))
}

fn described(exe: &Path) -> bool {
    exe.parent()
        .and_then(Path::parent)
        .is_some_and(|contents| contents.join("Info.plist").is_file())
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
        described: described(exe),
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

struct Saved {
    file: File,
    path: PathBuf,
}

fn shown(home: Option<&Path>, path: &Path) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

impl Logs {
    fn in_home(home: Option<OsString>, app: &str) -> Option<Logs> {
        let home = PathBuf::from(home?);
        home.is_absolute().then(|| Logs {
            dir: home.join("Library/Logs").join(app),
            home,
        })
    }

    fn name(started: u64, pid: u32) -> String {
        format!("{RUN}{}-{pid}{SUFFIX}", utc(started).replace(':', ""))
    }

    fn start(&self, name: &str, header: &str) -> io::Result<Saved> {
        fs::create_dir_all(&self.dir)?;
        let path = self.dir.join(name);
        let file = place(&path, header.as_bytes(), true)?;
        self.prune();
        Ok(Saved { file, path })
    }

    fn prune(&self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        let mut runs = Vec::new();
        let mut drafts = Vec::new();
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            if generated(&name) {
                if File::open(entry.path()).is_ok_and(|file| ours(&file, Leftover::Run)) {
                    runs.push(name);
                }
            } else if name.strip_prefix('.').is_some_and(generated) {
                drafts.push(name);
            }
        }
        runs.sort_unstable_by(|a, b| b.cmp(a));
        for name in runs.iter().skip(KEPT) {
            self.remove(name, Leftover::Run);
        }
        for name in &drafts {
            self.remove(name, Leftover::Draft);
        }
    }

    fn remove(&self, name: &str, leftover: Leftover) {
        let path = self.dir.join(name);
        let Ok(file) = File::open(&path) else {
            return;
        };
        if file.try_lock().is_err() {
            return;
        }
        if ours(&file, leftover) {
            let _ = fs::remove_file(&path);
        }
    }
}

fn ours(file: &File, leftover: Leftover) -> bool {
    let mark = format!("{MARK}\n");
    let mut first = Vec::with_capacity(mark.len());
    if file
        .take(mark.len() as u64)
        .read_to_end(&mut first)
        .is_err()
    {
        return false;
    }
    match leftover {
        Leftover::Run => first == mark.as_bytes(),
        Leftover::Draft => mark.as_bytes().starts_with(&first),
    }
}

#[derive(Clone, Copy)]
enum Leftover {
    Run,
    Draft,
}

fn generated(name: &str) -> bool {
    let Some(stamp) = name
        .strip_prefix(RUN)
        .and_then(|rest| rest.strip_suffix(SUFFIX))
    else {
        return false;
    };
    let Some((time, pid)) = stamp.split_once("Z-") else {
        return false;
    };
    time.len() == 17
        && time.bytes().enumerate().all(|(at, b)| match at {
            4 | 7 => b == b'-',
            10 => b == b'T',
            _ => b.is_ascii_digit(),
        })
        && !pid.is_empty()
        && pid.bytes().all(|b| b.is_ascii_digit())
        && pid.parse::<u32>().is_ok()
}

fn place(path: &Path, bytes: &[u8], append: bool) -> io::Result<File> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("a log path names no file"))?;
    let draft = path.with_file_name(format!(".{}", name.to_string_lossy()));
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .append(append)
        .create_new(true)
        .custom_flags(libc::O_EXLOCK)
        .open(&draft)?;
    let placed = file
        .write_all(bytes)
        .and_then(|()| fs::rename(&draft, path));
    if let Err(e) = placed {
        let _ = fs::remove_file(&draft);
        return Err(e);
    }
    Ok(file)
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

fn header(home: &Path, app: &str, exe: &Path, started: u64) -> String {
    let build = aion_build::dev().map_or("production", |_| "dev");
    let sysctl = |name| read_sysctl_string(name).unwrap_or_else(|| "unknown".to_string());
    format!(
        "{MARK}\napp: {app}\nexecutable: {}\nbuild: {build}\nengine: {REVISION}\nmachine: {}\nmacos: {}\nstarted: {}\n\n",
        shown(Some(home), exe),
        sysctl(c"hw.model"),
        sysctl(c"kern.osproductversion"),
        utc(started),
    )
}

fn arm() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some((exe, app)) = located(&exe) else {
        return;
    };
    let audience = audience(launch(&exe));
    if audience == Audience::Stderr {
        return;
    }
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let saved = Logs::in_home(std::env::var_os("HOME"), &app)
        .filter(|_| logged(audience))
        .and_then(|logs| {
            let name = Logs::name(started, std::process::id());
            logs.start(&name, &header(&logs.home, &app, &exe, started))
                .ok()
        });
    if !watched(audience, saved.is_some()) {
        return;
    }
    if let Err(e) = start_watcher(&exe, audience, saved.as_ref())
        && let Some(saved) = &saved
    {
        let _ = writeln!(&saved.file, "{MARK}: no watcher, so no ending follows: {e}");
    }
    if let Some(saved) = saved {
        let onto_stderr = redirects_stderr(audience) && point_stderr_at(&saved.file).is_ok();
        report_panics_with_backtraces(saved.file, onto_stderr);
    }
}

fn start_watcher(exe: &Path, audience: Audience, saved: Option<&Saved>) -> io::Result<()> {
    let (ready, signal) = io::pipe()?;
    let pipe =
        pipe_of(signal.as_fd()).ok_or_else(|| io::Error::other("the ready pipe is no pipe"))?;
    let mut watcher = Command::new(exe);
    watcher
        .env(WATCHER, marker(std::process::id(), pipe, audience))
        .stdin(signal)
        .stderr(Stdio::null());
    if !shares_stdout(audience) {
        watcher.stdout(Stdio::null());
    }
    if let Some(saved) = saved {
        watcher
            .env(LOG, &saved.path)
            .stderr(saved.file.try_clone()?);
    }
    start_through_a_starter(&mut watcher);
    let mut starter = watcher.spawn()?;
    drop(watcher);
    starter.wait()?;
    await_ready(ready)
}

fn start_through_a_starter(watcher: &mut Command) {
    unsafe { watcher.pre_exec(leave_the_watcher_to_launchd) };
}

fn leave_the_watcher_to_launchd() -> io::Result<()> {
    match unsafe { libc::fork() } {
        -1 => Err(io::Error::last_os_error()),
        0 => Ok(()),
        _ => exit_without_handlers(0),
    }
}

fn await_ready(mut ready: PipeReader) -> io::Result<()> {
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

fn report_panics_with_backtraces(log: File, onto_stderr: bool) {
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        report(info);
        let mut log = &log;
        if !onto_stderr {
            let _ = writeln!(log, "{info}");
        }
        let _ = writeln!(log, "{}", Backtrace::force_capture());
    }));
}

fn inherited() -> Option<Saved> {
    let path = PathBuf::from(std::env::var_os(LOG)?);
    let file = File::from(io::stderr().as_fd().try_clone_to_owned().ok()?);
    if let Ok(null) = File::open("/dev/null") {
        let _ = point_stderr_at(&null);
    }
    file.metadata()
        .ok()?
        .is_file()
        .then_some(Saved { file, path })
}

fn record(game: u32, audience: Audience) -> Option<()> {
    let (exe, app) = located(&std::env::current_exe().ok()?)?;
    let armed = File::open(&exe).ok()?;
    let saved = inherited();
    let exit = watch_exit(game).ok()?;
    signal_ready().ok()?;
    let ending = ending(wait_for_exit(&exit).ok()?);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let (notice, _published) = conclude(&app, ending, saved.as_ref(), home.as_deref());
    let notice = notice.filter(|_| alerts(audience))?;
    let places: Vec<PathBuf> = [current_path(&armed), Some(exe)]
        .into_iter()
        .flatten()
        .collect();
    let mut desktop = Desktop {
        app: &app,
        notice: &notice,
    };
    explain(
        identity(&armed.metadata().ok()?),
        &places,
        declared,
        &mut desktop,
    );
    Some(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Identity {
    dev: u64,
    ino: u64,
}

fn identity(found: &fs::Metadata) -> Identity {
    Identity {
        dev: found.dev(),
        ino: found.ino(),
    }
}

fn current_path(file: &File) -> Option<PathBuf> {
    let mut path = [0u8; libc::PATH_MAX as usize];
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, path.as_mut_ptr()) } == -1 {
        return None;
    }
    let path = std::ffi::CStr::from_bytes_until_nul(&path).ok()?;
    Some(PathBuf::from(OsStr::from_bytes(path.to_bytes())))
}

fn declared(bundle: &Path) -> Option<Identity> {
    let read = Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleExecutable", "raw", "-o", "-"])
        .arg(bundle.join("Contents/Info.plist"))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let name = read.status.success().then_some(read.stdout)?;
    let name = name.strip_suffix(b"\n").unwrap_or(&name);
    let found = fs::metadata(bundle.join("Contents/MacOS").join(OsStr::from_bytes(name))).ok()?;
    Some(identity(&found))
}

trait Ways {
    fn instance(&mut self, bundle: &Path) -> bool;
    fn applet(&mut self) -> bool;
    fn notice(&mut self);
}

fn explain(
    armed: Identity,
    places: &[PathBuf],
    declared: impl Fn(&Path) -> Option<Identity>,
    ways: &mut impl Ways,
) {
    let target = places
        .iter()
        .filter(|exe| bundle(exe).is_some())
        .filter_map(|exe| exe.ancestors().nth(3))
        .find(|bundle| declared(bundle) == Some(armed));
    if target.is_some_and(|bundle| ways.instance(bundle)) || ways.applet() {
        return;
    }
    ways.notice();
}

struct Desktop<'a> {
    app: &'a str,
    notice: &'a Notice,
}

impl Ways for Desktop<'_> {
    fn instance(&mut self, bundle: &Path) -> bool {
        let Ok(claim) = stake(&std::env::temp_dir(), self.notice) else {
            return false;
        };
        let opened = opened(bundle, &[(ALERT, claim.as_os_str())]);
        if !opened {
            let _ = fs::remove_file(&claim);
        }
        opened
    }

    fn applet(&mut self) -> bool {
        let Ok(stage) = nonce().map(|nonce| std::env::temp_dir().join(format!("{STAGED}{nonce}")))
        else {
            return false;
        };
        let applet = stage.join(format!("{}.app", self.app));
        let mut environment = vec![
            (NOTICE_TITLE, OsStr::new(&self.notice.title)),
            (NOTICE_TEXT, OsStr::new(&self.notice.body)),
        ];
        if let Some(log) = &self.notice.reveal {
            environment.push((NOTICE_LOG, log.as_os_str()));
        }
        let opened = compiled(&applet).is_ok() && opened(&applet, &environment);
        if !opened {
            let _ = fs::remove_dir_all(&stage);
        }
        opened
    }

    fn notice(&mut self) {
        CFUserNotification::display_notice(
            0.0,
            kCFUserNotificationStopAlertLevel,
            None,
            None,
            None,
            Some(&CFString::from_str(&self.notice.title)),
            Some(&CFString::from_str(&self.notice.body)),
            Some(&CFString::from_str(CLOSE)),
        );
    }
}

fn compiled(applet: &Path) -> io::Result<()> {
    fs::create_dir(
        applet
            .parent()
            .ok_or_else(|| io::Error::other("an applet has no folder"))?,
    )?;
    let built = Command::new("/usr/bin/osacompile")
        .arg("-o")
        .arg(applet)
        .args(
            APPLET_READS
                .iter()
                .chain(APPLET_SHOWS)
                .flat_map(|line| ["-e", line]),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !built.success() {
        return Err(io::Error::other(format!("osacompile ended with {built}")));
    }
    Ok(())
}

fn opened(bundle: &Path, environment: &[(&str, &OsStr)]) -> bool {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&bundle.to_string_lossy()));
    let (launched, answer) = mpsc::channel();
    let done = RcBlock::new(move |_: *mut NSRunningApplication, error: *mut NSError| {
        let _ = launched.send(error.is_null());
    });
    NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(
        &url,
        &configuration(environment),
        Some(&done),
    );
    answer.recv().unwrap_or(false)
}

fn configuration(environment: &[(&str, &OsStr)]) -> Retained<NSWorkspaceOpenConfiguration> {
    let names: Vec<Retained<NSString>> = environment
        .iter()
        .map(|(name, _)| NSString::from_str(name))
        .collect();
    let values: Vec<Retained<NSString>> = environment
        .iter()
        .map(|(_, value)| NSString::from_str(&value.to_string_lossy()))
        .collect();
    let names: Vec<&NSString> = names.iter().map(|name| &**name).collect();
    let configuration = NSWorkspaceOpenConfiguration::configuration();
    configuration.setCreatesNewApplicationInstance(true);
    configuration.setPromptsUserIfNeeded(false);
    configuration.setEnvironment(&NSDictionary::from_retained_objects(&names, &values));
    configuration
}

fn nonce() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn stake(dir: &Path, notice: &Notice) -> io::Result<PathBuf> {
    let path = dir.join(format!("{CLAIMED}{}", nonce()?));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    let reveal = notice
        .reveal
        .as_deref()
        .map_or(&[][..], |log| log.as_os_str().as_bytes());
    let claim = [
        CLAIM.as_bytes(),
        b"\n",
        notice.title.as_bytes(),
        b"\0",
        reveal,
        b"\0",
        notice.body.as_bytes(),
    ]
    .concat();
    if let Err(e) = file.write_all(&claim) {
        let _ = fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}

fn claimed(path: &Path) -> Option<Notice> {
    let nonce = path.file_name()?.to_str()?.strip_prefix(CLAIMED)?;
    let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    (nonce.len() == 32 && nonce.bytes().all(hex)).then_some(())?;
    let bytes = fs::read(path).ok()?;
    let rest = bytes.strip_prefix(CLAIM.as_bytes())?.strip_prefix(b"\n")?;
    let mut fields = rest.splitn(3, |&b| b == 0);
    let title = String::from_utf8_lossy(fields.next()?).into_owned();
    let reveal = fields.next()?;
    let body = String::from_utf8_lossy(fields.next()?).into_owned();
    fs::remove_file(path).ok()?;
    Some(Notice {
        title,
        body,
        reveal: (!reveal.is_empty()).then(|| PathBuf::from(OsStr::from_bytes(reveal))),
    })
}

fn show_the_handed_alert(notice: Notice) -> Option<()> {
    let (exe, _) = located(&std::env::current_exe().ok()?)?;
    alerts(audience(launch(&exe))).then_some(())?;
    let _held = notice.reveal.as_deref().and_then(held);
    objc2::rc::autoreleasepool(|_| present(&notice));
    Some(())
}

fn held(log: &Path) -> Option<File> {
    let file = File::open(log).ok()?;
    file.try_lock_shared().ok()?;
    Some(file)
}

fn conclude(
    app: &str,
    ending: Ending,
    saved: Option<&Saved>,
    home: Option<&Path>,
) -> (Option<Notice>, Option<File>) {
    let shot = saved.map(|saved| snapshot(&saved.file, ending));
    let published = match (saved, &shot) {
        (Some(saved), Some(Ok(bytes))) => place(&saved.path, bytes, false)
            .and_then(|file| file.lock_shared().map(|()| file))
            .ok(),
        _ => None,
    };
    let text = match &shot {
        Some(Ok(bytes)) => String::from_utf8_lossy(bytes).into_owned(),
        _ => String::new(),
    };
    let record = match (saved, &published) {
        (Some(saved), Some(_)) => FatalRecord::Saved {
            home,
            path: &saved.path,
        },
        _ => FatalRecord::Unsaved,
    };
    (notice(app, ending, &text, record), published)
}

fn signal_ready() -> io::Result<()> {
    let ready = io::stdin().as_fd().try_clone_to_owned()?;
    File::from(ready).write_all(b"\n")
}

fn snapshot(live: &File, ending: Ending) -> io::Result<Vec<u8>> {
    let len = usize::try_from(live.metadata()?.len()).map_err(io::Error::other)?;
    let mut last = *b"\n";
    if let Some(at) = len.checked_sub(1) {
        live.read_exact_at(&mut last, at as u64)?;
    }
    let break_line = if &last == b"\n" { "" } else { "\n" };
    let ended = format!("{break_line}ended: {ending}\n");
    if len + ended.len() <= CAP {
        let mut bytes = vec![0; len];
        live.read_exact_at(&mut bytes, 0)?;
        bytes.extend(ended.as_bytes());
        return Ok(bytes);
    }
    let mut head = vec![0; HEAD];
    live.read_exact_at(&mut head, 0)?;
    let header = head
        .windows(2)
        .position(|pair| pair == b"\n\n")
        .map_or(0, |at| at + 2);
    let keep = CAP - header - CUT - ended.len();
    let mut tail = vec![0; keep];
    live.read_exact_at(&mut tail, (len - keep) as u64)?;
    let boundary = tail
        .iter()
        .take(4)
        .position(|&b| b & 0xc0 != 0x80)
        .unwrap_or(0);
    let tail = &tail[boundary..];
    let marker = format!("[{} bytes cut]\n", len - header - tail.len());
    Ok([&head[..header], marker.as_bytes(), tail, ended.as_bytes()].concat())
}

#[derive(Debug, PartialEq, Eq)]
struct Notice {
    title: String,
    body: String,
    reveal: Option<PathBuf>,
}

fn wording(text: &str) -> String {
    match text.char_indices().nth(WORDING) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}

#[derive(Clone, Copy, Debug)]
pub enum FatalRecord<'a> {
    Saved {
        home: Option<&'a Path>,
        path: &'a Path,
    },
    Unsaved,
}

fn notice(app: &str, ending: Ending, log: &str, record: FatalRecord<'_>) -> Option<Notice> {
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
    let (place, reveal) = match record {
        FatalRecord::Saved { home, path } => (
            format!("The log is at {}.", shown(home, path)),
            Some(path.to_path_buf()),
        ),
        FatalRecord::Unsaved => (UNSAVED.to_string(), None),
    };
    Some(Notice {
        title: title(app),
        body: format!("{}\n\n{place}", cause.as_deref().unwrap_or(INTERNAL)),
        reveal,
    })
}

fn title(app: &str) -> String {
    format!("{app} stopped because of an error")
}

fn alert(mtm: MainThreadMarker, notice: &Notice) -> Retained<NSAlert> {
    let alert = NSAlert::new(mtm);
    alert.setAlertStyle(NSAlertStyle::Critical);
    alert.setMessageText(&NSString::from_str(&notice.title));
    alert.setInformativeText(&NSString::from_str(&notice.body));
    alert.addButtonWithTitle(&NSString::from_str(CLOSE));
    if notice.reveal.is_some() {
        alert.addButtonWithTitle(&NSString::from_str(REVEAL));
    }
    alert
}

fn present(notice: &Notice) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    app.finishLaunching();
    let alert = alert(mtm, notice);
    alert.layout();
    alert.window().orderFrontRegardless();
    let answer = alert.runModal();
    if let Some(log) = &notice.reveal
        && answer == NSAlertSecondButtonReturn
    {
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
    record: FatalRecord<'_>,
) -> Option<Retained<NSAlert>> {
    notice(app, ending(status), log, record).map(|notice| alert(mtm, &notice))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::net::UnixStream;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aion-fatal-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn live(path: &Path) -> Saved {
        Saved {
            file: OpenOptions::new()
                .read(true)
                .append(true)
                .open(path)
                .unwrap(),
            path: path.to_path_buf(),
        }
    }

    const MISSING: &str = "aionios-fatal 1\napp: Die\n\nError: a stale error\nwarning\nError: could not load assets/missing.png\n\nCaused by:\n    No such file or directory (os error 2)\n";
    const TITLE: &str = "Die stopped because of an error";
    const CAUSE: &str = "could not load assets/missing.png";

    #[test]
    fn only_an_undriven_bundle_arms_and_its_stderr_and_description_choose_the_audience() {
        for bundled in [false, true] {
            for described in [false, true] {
                for stderr in [Stream::Discarded, Stream::Read, Stream::Kept] {
                    for driven in [false, true] {
                        let launch = Launch {
                            bundled,
                            described,
                            stderr,
                            driven,
                        };
                        let want = match (bundled && !driven, stderr, described) {
                            (true, Stream::Discarded, true) => Audience::Player,
                            (true, Stream::Discarded, false) => Audience::Log,
                            (true, Stream::Read, true) => Audience::Launcher,
                            _ => Audience::Stderr,
                        };
                        assert_eq!(audience(launch), want, "{launch:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn each_audience_gets_its_duties_and_an_alert_needs_no_log() {
        for (audience, log, with_log, without_log, alert, stdout, stderr) in [
            (Audience::Stderr, false, false, false, false, false, false),
            (Audience::Log, true, true, false, false, true, true),
            (Audience::Player, true, true, true, true, false, true),
            (Audience::Launcher, true, true, true, true, false, false),
        ] {
            assert_eq!(logged(audience), log, "{audience:?}");
            assert_eq!(watched(audience, true), with_log, "{audience:?}");
            assert_eq!(watched(audience, false), without_log, "{audience:?}");
            assert_eq!(alerts(audience), alert, "{audience:?}");
            assert_eq!(shares_stdout(audience), stdout, "{audience:?}");
            assert_eq!(redirects_stderr(audience), stderr, "{audience:?}");
        }
    }

    #[test]
    fn a_stream_is_discarded_on_the_null_device_and_read_on_a_pipe_or_socket() {
        let dir = scratch("stream");
        let null = File::open("/dev/null").unwrap();
        let zero = File::open("/dev/zero").unwrap();
        let (reader, writer) = io::pipe().unwrap();
        let (socket, _peer) = UnixStream::pair().unwrap();
        let file = File::create(dir.join("file")).unwrap();
        assert_eq!(stream(null.as_fd()), Stream::Discarded);
        assert_eq!(stream(reader.as_fd()), Stream::Read);
        assert_eq!(stream(writer.as_fd()), Stream::Read);
        assert_eq!(stream(socket.as_fd()), Stream::Read);
        assert_eq!(stream(file.as_fd()), Stream::Kept);
        assert_eq!(stream(zero.as_fd()), Stream::Kept);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_a_marker_naming_the_inherited_pipe_makes_a_watcher() {
        let (game, pipe) = (4821, 77);
        assert_eq!(marker(game, pipe, Audience::Player), "4821:77:player");
        for audience in [Audience::Log, Audience::Player, Audience::Launcher] {
            let text = marker(game, pipe, audience);
            let text = OsStr::new(&text);
            assert_eq!(role(text, Some(pipe)), Role::Watcher(game, audience));
            assert_eq!(role(text, Some(pipe + 1)), Role::Stale);
            assert_eq!(role(text, None), Role::Stale);
        }
        for stale in [
            "",
            "4821",
            "4821:77",
            "x:77:log",
            "4821:x:log",
            "-1:77:log",
            "4821:77:stderr",
            "4821:77:Log",
            "4821:77:log:1",
        ] {
            assert_eq!(role(OsStr::new(stale), Some(pipe)), Role::Stale, "{stale}");
        }
        let unreadable = OsStr::from_bytes(b"4821:77:\xfflog");
        assert_eq!(role(unreadable, Some(pipe)), Role::Stale);
    }

    #[test]
    fn a_pipe_is_known_by_its_inode_and_nothing_else_is_a_pipe() {
        let dir = scratch("pipe");
        let ino = |fd: BorrowedFd<'_>| {
            File::from(fd.try_clone_to_owned().unwrap())
                .metadata()
                .unwrap()
                .ino()
        };
        let (reader, writer) = io::pipe().unwrap();
        let (_other, another) = io::pipe().unwrap();
        assert_eq!(pipe_of(writer.as_fd()), Some(ino(writer.as_fd())));
        assert_eq!(pipe_of(reader.as_fd()), Some(ino(reader.as_fd())));
        assert_ne!(pipe_of(writer.as_fd()), pipe_of(another.as_fd()));
        let (socket, _peer) = UnixStream::pair().unwrap();
        let file = File::create(dir.join("file")).unwrap();
        let null = File::open("/dev/null").unwrap();
        assert_eq!(pipe_of(socket.as_fd()), None);
        assert_eq!(pipe_of(file.as_fd()), None);
        assert_eq!(pipe_of(null.as_fd()), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn readiness_is_one_byte_and_an_end_without_it_is_a_failed_watcher() {
        let (ready, mut signal) = io::pipe().unwrap();
        signal.write_all(b"\n").unwrap();
        assert!(await_ready(ready).is_ok());
        let (ready, signal) = io::pipe().unwrap();
        drop(signal);
        assert_eq!(
            await_ready(ready).unwrap_err().to_string(),
            "the watcher ended before it was ready"
        );
    }

    #[test]
    fn a_bundle_is_found_through_its_launch_path_its_resolved_folder_or_its_resolved_file() {
        let home = scratch("located").canonicalize().unwrap();
        let macos = home.join("Die.app/Contents/MacOS");
        fs::create_dir_all(&macos).unwrap();
        let exe = macos.join("die");
        fs::write(&exe, "").unwrap();
        let loose = home.join("elsewhere/die");
        fs::create_dir_all(loose.parent().unwrap()).unwrap();
        fs::write(&loose, "").unwrap();
        let pointed = home.join("Pointed.app/Contents/MacOS/die");
        fs::create_dir_all(pointed.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&loose, &pointed).unwrap();
        std::os::unix::fs::symlink(&loose, macos.join("outgoing")).unwrap();
        std::os::unix::fs::symlink(&macos, home.join("link")).unwrap();
        std::os::unix::fs::symlink(&exe, home.join("shortcut")).unwrap();
        let die = |path: &Path| Some((path.to_path_buf(), "Die".to_string()));
        assert_eq!(located(&exe), die(&exe));
        assert_eq!(located(&home.join("link/die")), die(&exe));
        assert_eq!(located(&home.join("shortcut")), die(&exe));
        assert_eq!(
            located(&home.join("link/outgoing")),
            die(&macos.join("outgoing"))
        );
        assert_eq!(
            located(&pointed),
            Some((pointed.clone(), "Pointed".to_string()))
        );
        let other = home.join("Other.app/Contents/MacOS/die");
        fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&exe, &other).unwrap();
        assert_eq!(located(&other), Some((other.clone(), "Other".to_string())));
        assert_eq!(located(&loose), None);
        assert_eq!(located(&home.join("missing/die")), None);
        let cased = home.join("die.app/contents/macos/die");
        assert_eq!(cased.exists(), home.join("DIE.APP").exists());
        if cased.exists() {
            assert_eq!(located(&cased), die(&exe));
            assert_eq!(
                located(&home.join("die.app/contents/macos/outgoing")),
                die(&macos.join("outgoing"))
            );
        }
        fs::remove_dir_all(&home).unwrap();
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
    fn only_an_info_plist_file_in_contents_describes_a_bundle() {
        let dir = scratch("described");
        let exe = |app: &str| {
            let macos = dir.join(app).join("Contents/MacOS");
            fs::create_dir_all(&macos).unwrap();
            macos.join("die")
        };
        let listed = exe("Listed.app");
        fs::write(dir.join("Listed.app/Contents/Info.plist"), "<plist/>").unwrap();
        let bare = exe("Bare.app");
        let folder = exe("Folder.app");
        fs::create_dir_all(dir.join("Folder.app/Contents/Info.plist")).unwrap();
        let inside = exe("Inside.app");
        fs::write(dir.join("Inside.app/Contents/MacOS/Info.plist"), "<plist/>").unwrap();
        assert!(described(&listed));
        assert!(!described(&bare));
        assert!(!described(&folder));
        assert!(!described(&inside));
        assert!(!described(Path::new("die")));
        fs::remove_dir_all(&dir).unwrap();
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
        let home = Path::new("/Users/p");
        let path = home.join("Library/Logs/Die/run-2026-12-18T180116Z-4821.log");
        let kept = FatalRecord::Saved {
            home: Some(home),
            path: &path,
        };
        let body = |cause: &str| {
            format!("{cause}\n\nThe log is at ~/Library/Logs/Die/run-2026-12-18T180116Z-4821.log.")
        };
        for ending in [Ending::Exit(0), Ending::Signal(9), Ending::Signal(11)] {
            for record in [kept, FatalRecord::Unsaved] {
                assert_eq!(notice("Die", ending, MISSING, record), None, "{ending}");
            }
        }
        assert_eq!(
            notice("Die", Ending::Exit(1), MISSING, kept),
            Some(Notice {
                title: TITLE.into(),
                body: body(CAUSE),
                reveal: Some(path.clone()),
            })
        );
        let internal = notice("Die", Ending::Exit(101), MISSING, kept).unwrap();
        assert_eq!(internal.body, body(INTERNAL));
        let silent = notice(
            "Die",
            Ending::Exit(3),
            "aionios-fatal 1\n\nended: exit 3\n",
            kept,
        );
        assert_eq!(silent.unwrap().body, body(INTERNAL));
        let long = format!("Error: {}\n", "é".repeat(WORDING + 9));
        let cut = notice("Die", Ending::Exit(1), &long, kept).unwrap();
        assert_eq!(cut.body, body(&format!("{}…", "é".repeat(WORDING))));
        let elsewhere = FatalRecord::Saved {
            home: None,
            path: &path,
        };
        let elsewhere = notice("Die", Ending::Exit(1), MISSING, elsewhere).unwrap();
        assert!(
            elsewhere
                .body
                .ends_with(&format!("The log is at {}.", path.display())),
            "{}",
            elsewhere.body
        );
        assert_eq!(
            notice("Die", Ending::Exit(1), "", FatalRecord::Unsaved),
            Some(Notice {
                title: TITLE.into(),
                body: format!("{INTERNAL}\n\n{UNSAVED}"),
                reveal: None,
            })
        );
    }

    #[test]
    fn a_launch_asks_launch_services_for_a_new_activated_instance_without_prompts() {
        let text = OsString::from(format!("{CAUSE} é😀"));
        let environment = [(ALERT, OsStr::new("/tmp/claim")), (NOTICE_TEXT, &text)];
        let configuration = configuration(&environment);
        assert!(configuration.createsNewApplicationInstance());
        assert!(configuration.activates());
        assert!(!configuration.promptsUserIfNeeded());
        let given = configuration.environment();
        assert_eq!(given.count(), environment.len());
        for (name, value) in environment {
            let found = given.objectForKey(&NSString::from_str(name)).unwrap();
            assert_eq!(OsString::from(found.to_string()), value, "{name}");
        }
    }

    #[test]
    fn a_claim_carries_the_notice_once_and_only_an_engine_claim_is_taken() {
        let dir = scratch("claim");
        let log = Path::new("/Users/p/Library/Logs/Die/run-2026-12-18T180116Z-4821.log");
        for reveal in [Some(log.to_path_buf()), None] {
            let notice = Notice {
                title: TITLE.into(),
                body: format!("{CAUSE} é😀\n\nThe log is at ~/Library/Logs/Die/run.log."),
                reveal,
            };
            let claim = stake(&dir, &notice).unwrap();
            let name = claim.file_name().unwrap().to_str().unwrap();
            assert_eq!(name.len(), CLAIMED.len() + 32, "{name}");
            assert_eq!(claim.metadata().unwrap().mode() & 0o777, 0o600);
            assert_eq!(claimed(&claim), Some(notice));
            assert!(!claim.exists());
            assert_eq!(claimed(&claim), None);
        }
        let engine = format!("{CLAIM}\n{TITLE}\0\0{CAUSE}");
        let hex: String = (0..32u32)
            .map(|at| char::from_digit(at * 7 % 16, 16).unwrap())
            .collect();
        let kept = [
            (
                format!("{CLAIMED}{hex}"),
                "another program's\0file\0with fields".to_string(),
            ),
            (format!("{CLAIMED}{hex}0"), engine.clone()),
            (format!("{CLAIMED}{}", hex.to_uppercase()), engine.clone()),
            (format!("{CLAIMED}{}", &hex[1..]), engine.clone()),
            (format!("aionios-other-{hex}"), engine.clone()),
            (
                format!("{CLAIMED}{}", hex.replace('0', "/")),
                engine.clone(),
            ),
        ];
        for (name, text) in &kept {
            let path = dir.join(name);
            if fs::create_dir_all(path.parent().unwrap()).is_ok() && fs::write(&path, text).is_ok()
            {
                assert_eq!(claimed(&path), None, "{name}");
                assert_eq!(&fs::read_to_string(&path).unwrap(), text, "{name}");
            }
        }
        let folder = dir.join(format!(
            "{CLAIMED}{}",
            hex.chars().rev().collect::<String>()
        ));
        fs::create_dir(&folder).unwrap();
        assert_eq!(claimed(&folder), None);
        assert!(folder.is_dir());
        assert_eq!(
            claimed(&dir.join(format!("{CLAIMED}{}", "f".repeat(32)))),
            None
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[derive(Default)]
    struct Fake {
        refused: Vec<&'static str>,
        asked: Vec<String>,
    }

    impl Ways for Fake {
        fn instance(&mut self, bundle: &Path) -> bool {
            self.asked.push(format!("instance {}", bundle.display()));
            !self.refused.contains(&"instance")
        }

        fn applet(&mut self) -> bool {
            self.asked.push("applet".into());
            !self.refused.contains(&"applet")
        }

        fn notice(&mut self) {
            self.asked.push("notice".into());
        }
    }

    struct Case<'a> {
        name: &'a str,
        places: Vec<PathBuf>,
        bundles: &'a [(&'a str, Identity)],
        refused: &'a [&'static str],
    }

    impl<'a> Case<'a> {
        fn new<const N: usize>(
            name: &'a str,
            places: [PathBuf; N],
            bundles: &'a [(&'a str, Identity)],
            refused: &'a [&'static str],
        ) -> Self {
            Case {
                name,
                places: places.into(),
                bundles,
                refused,
            }
        }
    }

    fn declaring<'a>(
        bundles: &'a [(&'a str, Identity)],
    ) -> impl Fn(&Path) -> Option<Identity> + 'a {
        move |bundle| {
            bundles
                .iter()
                .find(|(root, _)| bundle == Path::new(&format!("/{root}/Die.app")))
                .map(|(_, found)| *found)
        }
    }

    #[test]
    fn only_the_bundle_that_declares_the_armed_executable_starts_and_a_refusal_falls_back() {
        const ARMED: Identity = Identity { dev: 1, ino: 10 };
        const OTHER: Identity = Identity { dev: 1, ino: 11 };
        let exe = |root: &str| PathBuf::from(format!("/{root}/Die.app/Contents/MacOS/die"));
        let cases = [
            Case::new("match", [exe("g"), exe("g")], &[("g", ARMED)], &[]),
            Case::new("moved", [exe("m"), exe("g")], &[("m", ARMED)], &[]),
            Case::new(
                "moved past another build",
                [exe("m"), exe("g")],
                &[("m", ARMED), ("g", OTHER)],
                &[],
            ),
            Case::new("replaced", [exe("g"), exe("g")], &[("g", OTHER)], &[]),
            Case::new("declares another", [exe("g")], &[("g", OTHER)], &[]),
            Case::new("gone", [exe("g")], &[], &[]),
            Case::new("loose", [PathBuf::from("/g/die")], &[("g", ARMED)], &[]),
            Case::new("refused", [exe("g")], &[("g", ARMED)], &["instance"]),
            Case::new(
                "refused twice",
                [exe("g")],
                &[("g", ARMED)],
                &["instance", "applet"],
            ),
            Case::new(
                "declares another, applet refused",
                [exe("g")],
                &[("g", OTHER)],
                &["applet"],
            ),
        ];
        let asked: [&[&str]; 10] = [
            &["instance /g/Die.app"],
            &["instance /m/Die.app"],
            &["instance /m/Die.app"],
            &["applet"],
            &["applet"],
            &["applet"],
            &["applet"],
            &["instance /g/Die.app", "applet"],
            &["instance /g/Die.app", "applet", "notice"],
            &["applet", "notice"],
        ];
        for (case, asked) in cases.iter().zip(asked) {
            let mut fake = Fake {
                refused: case.refused.to_vec(),
                ..Fake::default()
            };
            explain(ARMED, &case.places, declaring(case.bundles), &mut fake);
            assert_eq!(fake.asked, asked, "{}", case.name);
        }
    }

    #[test]
    fn a_held_executable_is_found_where_its_bundle_moved_and_only_its_own_bundle_declares_it() {
        let home = scratch("armed").canonicalize().unwrap();
        let build = |root: &str, name: &str, declares: &str| {
            let macos = home.join(root).join("Die.app/Contents/MacOS");
            fs::create_dir_all(&macos).unwrap();
            let plist = macos.parent().unwrap().join("Info.plist");
            fs::write(
                &plist,
                format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>{declares}</string></dict></plist>\n"
                ),
            )
            .unwrap();
            fs::write(macos.join(name), root).unwrap();
            macos.join(name)
        };
        let saved = build("a", "die", "die");
        let armed = File::open(&saved).unwrap();
        let own = identity(&armed.metadata().unwrap());
        assert_eq!(current_path(&armed), Some(saved.clone()));
        assert_eq!(declared(&home.join("a/Die.app")), Some(own));
        fs::create_dir(home.join("b")).unwrap();
        fs::rename(home.join("a/Die.app"), home.join("b/Die.app")).unwrap();
        build("a", "die", "die");
        let moved = current_path(&armed).unwrap();
        assert_eq!(moved, home.join("b/Die.app/Contents/MacOS/die"));
        assert_ne!(declared(&home.join("a/Die.app")), Some(own));
        let plist = home.join("b/Die.app/Contents/Info.plist");
        let binary = Command::new("/usr/bin/plutil")
            .args(["-convert", "binary1"])
            .arg(&plist)
            .status()
            .unwrap();
        assert!(binary.success());
        assert!(!fs::read(&plist).unwrap().starts_with(b"<?xml"));
        assert_eq!(declared(&home.join("b/Die.app")), Some(own));
        let mut fake = Fake::default();
        explain(own, &[moved, saved.clone()], declared, &mut fake);
        assert_eq!(
            fake.asked,
            [format!("instance {}", home.join("b/Die.app").display())]
        );
        let launcher = build("c", "die", "bootstrap");
        build("c", "bootstrap", "bootstrap");
        let game = identity(&fs::metadata(&launcher).unwrap());
        assert_ne!(declared(&home.join("c/Die.app")), Some(game));
        let mut fake = Fake::default();
        explain(game, &[launcher], declared, &mut fake);
        assert_eq!(fake.asked, ["applet"]);
        fs::remove_file(home.join("b/Die.app/Contents/MacOS/die")).unwrap();
        assert_eq!(declared(&home.join("b/Die.app")), None);
        assert_eq!(declared(&home.join("missing/Die.app")), None);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_shown_log_is_kept_from_pruning_while_its_alert_holds_it() {
        let home = scratch("held");
        let logs = Logs::in_home(Some(home.clone().into()), "Die").unwrap();
        fs::create_dir_all(&logs.dir).unwrap();
        let path = logs.dir.join("run-2026-01-01T000000Z-1.log");
        fs::write(&path, format!("{MARK}\napp: Die\n\nError: {CAUSE}\n")).unwrap();
        let saved = live(&path);
        let (notice, published) = conclude("Die", Ending::Exit(1), Some(&saved), Some(&home));
        let shown = notice.unwrap().reveal.unwrap();
        drop(saved);
        let hold = held(&shown).unwrap();
        drop(published);
        for day in 2..=7 {
            let newer = logs.dir.join(format!("run-2026-01-{day:02}T000000Z-1.log"));
            fs::write(newer, format!("{MARK}\n\nended: exit 0\n")).unwrap();
        }
        logs.prune();
        assert!(shown.exists());
        drop(hold);
        logs.prune();
        assert!(!shown.exists());
        assert_eq!(held(&shown).map(drop), None);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn the_applet_reads_its_title_text_and_log_from_its_environment_as_utf8() {
        let given = [
            (NOTICE_TITLE, "Café stopped because of an error"),
            (
                NOTICE_TEXT,
                "could not load é😀 \"$HOME\" \\n\n\nThe log is at ~/José/run.log.",
            ),
            (NOTICE_LOG, "/Users/José/Library/Logs/Café/run-é.log"),
        ];
        for log in [given[2].1, ""] {
            let read = Command::new("/usr/bin/osascript")
                .args(APPLET_READS.iter().flat_map(|line| ["-e", line]))
                .args([
                    "-e",
                    "return alertTitle & \"|\" & alertText & \"|\" & logPath",
                ])
                .env_clear()
                .envs(given[..2].iter().copied())
                .env(NOTICE_LOG, log)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .unwrap();
            assert!(read.status.success(), "{log}");
            assert_eq!(
                String::from_utf8(read.stdout).unwrap(),
                format!("{}|{}|{log}\n", given[0].1, given[1].1)
            );
        }
    }

    #[test]
    fn the_applet_compiles_into_its_own_folder_and_a_used_folder_is_refused() {
        let dir = scratch("applet");
        let applet = dir
            .join(format!("{STAGED}{}", nonce().unwrap()))
            .join("Die.app");
        compiled(&applet).unwrap();
        assert!(
            applet
                .join("Contents/Resources/Scripts/main.scpt")
                .is_file()
        );
        let script = Command::new("/usr/bin/osadecompile")
            .arg(applet.join("Contents/Resources/Scripts/main.scpt"))
            .output()
            .unwrap();
        let lines: Vec<String> = String::from_utf8(script.stdout)
            .unwrap()
            .lines()
            .map(|line| line.trim().to_string())
            .collect();
        assert_eq!(lines, [APPLET_READS, APPLET_SHOWS].concat());
        assert!(compiled(&applet).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_ending_is_published_on_a_new_inode_that_later_writes_never_reach() {
        let home = scratch("publish");
        let dir = home.join("Library/Logs/Die");
        fs::create_dir_all(&dir).unwrap();
        let name = "run-2026-12-18T180116Z-4821.log";
        let path = dir.join(name);
        fs::write(&path, MISSING).unwrap();
        let saved = live(&path);
        let inode = saved.file.metadata().unwrap().ino();
        let (notice, published) = conclude("Die", Ending::Exit(1), Some(&saved), Some(&home));
        let published = published.unwrap();
        assert_eq!(
            notice,
            Some(Notice {
                title: TITLE.into(),
                body: format!("{CAUSE}\n\nThe log is at ~/Library/Logs/Die/{name}."),
                reveal: Some(path.clone()),
            })
        );
        let ended = format!("{MISSING}ended: exit 1\n");
        assert_eq!(fs::read_to_string(&path).unwrap(), ended);
        assert_ne!(fs::metadata(&path).unwrap().ino(), inode);
        assert!(File::open(&path).unwrap().try_lock().is_err());
        writeln!(&saved.file, "written by a descendant after the ending").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), ended);
        drop(published);
        let left: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(left, [name]);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn the_notice_reads_only_the_bounded_snapshot() {
        let home = scratch("bounded");
        let path = home.join("run.log");
        let lines: String = (0..40_000).map(|n| format!("line {n:06}\n")).collect();
        fs::write(
            &path,
            format!("aionios-fatal 1\n\nError: an error the cut removes\n{lines}"),
        )
        .unwrap();
        let saved = Saved {
            file: File::open(&path).unwrap(),
            path: path.clone(),
        };
        let (notice, _published) = conclude("Die", Ending::Exit(1), Some(&saved), Some(&home));
        assert_eq!(
            notice.unwrap().body,
            format!("{INTERNAL}\n\nThe log is at ~/run.log.")
        );
        assert!(fs::metadata(&path).unwrap().len() <= CAP as u64);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_log_that_cannot_be_published_still_gives_the_notice_without_show_log() {
        let home = scratch("unsaved");
        let path = home.join("run.log");
        fs::write(&path, MISSING).unwrap();
        let unplaced = Saved {
            file: File::open(&path).unwrap(),
            path: home.join("gone/run.log"),
        };
        let (unsaved, published) = conclude("Die", Ending::Exit(1), Some(&unplaced), Some(&home));
        assert!(published.is_none());
        assert_eq!(
            unsaved,
            Some(Notice {
                title: TITLE.into(),
                body: format!("{CAUSE}\n\n{UNSAVED}"),
                reveal: None,
            })
        );
        let unreadable = Saved {
            file: OpenOptions::new().append(true).open(&path).unwrap(),
            path: path.clone(),
        };
        let (unread, published) = conclude("Die", Ending::Exit(1), Some(&unreadable), Some(&home));
        assert!(published.is_none());
        assert_eq!(unread.unwrap().body, format!("{INTERNAL}\n\n{UNSAVED}"));
        assert_eq!(fs::read_to_string(&path).unwrap(), MISSING);
        let (missing, _) = conclude("Die", Ending::Exit(1), None, Some(&home));
        assert_eq!(
            missing,
            Some(Notice {
                title: TITLE.into(),
                body: format!("{INTERNAL}\n\n{UNSAVED}"),
                reveal: None,
            })
        );
        let (clean, _) = conclude("Die", Ending::Exit(0), Some(&live(&path)), None);
        assert_eq!(clean, None);
        fs::remove_dir_all(&home).unwrap();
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
        assert_eq!(logs.dir, Path::new("/Users/p/Library/Logs/Die"));
        let name = Logs::name(1_766_059_199, 4821);
        assert_eq!(name, "run-2025-12-18T115959Z-4821.log");
        let path = logs.dir.join(&name);
        assert_eq!(
            shown(Some(&logs.home), &path),
            "~/Library/Logs/Die/run-2025-12-18T115959Z-4821.log"
        );
        let app = Path::new("/Applications/Die.app");
        assert_eq!(shown(Some(&logs.home), app), "/Applications/Die.app");
        assert_eq!(shown(None, &path), path.display().to_string());
    }

    #[test]
    fn only_a_generated_name_is_an_engine_log() {
        for name in [
            "run-2026-12-18T180116Z-4821.log",
            "run-0000-00-00T000000Z-0.log",
            "run-9999-12-31T235959Z-4294967295.log",
        ] {
            assert!(generated(name), "{name}");
        }
        for name in [
            "run-01.log",
            "run-.log",
            "run-2026-12-18T180116Z-.log",
            "run-2026-12-18T180116Z-4294967296.log",
            "run-2026-12-18T180116Z-+48.log",
            "run-2026-12-18T180116Z-48x.log",
            "run-2026-12-18T18:01:16Z-4821.log",
            "run-2026-12-18 180116Z-4821.log",
            "run-2026-12-18T1801160Z-4821.log",
            "run-2026-12-18T180116Z-4821.txt",
            "Run-2026-12-18T180116Z-4821.log",
            ".run-2026-12-18T180116Z-4821.log",
            "run-2026-12-18T180116Z-4821.log.bak",
        ] {
            assert!(!generated(name), "{name}");
        }
    }

    #[test]
    fn each_run_gets_its_own_log_and_only_dead_engine_runs_past_the_newest_are_pruned() {
        let home = scratch("prune");
        let logs = Logs::in_home(Some(home.clone().into()), "Die").unwrap();
        fs::create_dir_all(&logs.dir).unwrap();
        let engine = |text: &str| format!("{MARK}\napp: Die\n\n{text}");
        let old = |day: u32| format!("run-2026-01-{day:02}T000000Z-1.log");
        for day in 1..=7 {
            fs::write(logs.dir.join(old(day)), engine("ended: exit 0\n")).unwrap();
        }
        let live = logs.dir.join("run-2025-06-01T000000Z-2.log");
        fs::write(&live, engine("live\n")).unwrap();
        let holder = File::open(&live).unwrap();
        holder.try_lock().unwrap();
        let foreign = [
            ("notes.txt", "kept\n".to_string()),
            ("run-01.log", "another logger\n".to_string()),
            ("run-01-copy.log", engine("copied by hand\n")),
            (
                "run-2026-06-01T000000Z-9.log",
                "another logger\n".to_string(),
            ),
            (
                ".run-2026-12-17T000000Z-8.log",
                "another logger\n".to_string(),
            ),
            (".run-2026-12-17T000000Z-9.log", format!("{MARK}0\n")),
            (
                "run-2020-01-01T000000Z-9.log",
                "another logger\n".to_string(),
            ),
            ("run-2020-01-02T000000Z-9.log", format!("{MARK}2\n")),
            ("run-2020-01-03T000000Z-9.log", String::new()),
        ];
        for (name, text) in &foreign {
            fs::write(logs.dir.join(name), text).unwrap();
        }
        let linked = logs.dir.join("run-2020-01-04T000000Z-9.log");
        let outside = home.join("outside.log");
        fs::write(&outside, engine("outside\n")).unwrap();
        std::os::unix::fs::symlink(&outside, &linked).unwrap();
        let folder = logs.dir.join("run-2020-01-05T000000Z-9.log");
        fs::create_dir(&folder).unwrap();
        let abandoned = logs.dir.join(".run-2026-12-17T000000Z-5.log");
        fs::write(&abandoned, engine("partial")).unwrap();
        let started = logs.dir.join(".run-2026-12-17T000000Z-7.log");
        fs::write(&started, &MARK[..7]).unwrap();
        let placing = logs.dir.join(".run-2026-12-17T000000Z-6.log");
        fs::write(&placing, "").unwrap();
        let placer = File::open(&placing).unwrap();
        placer.try_lock().unwrap();
        fs::write(logs.dir.join(".notes"), "kept\n").unwrap();
        let mut own = logs
            .start("run-2026-12-18T000000Z-3.log", &engine(""))
            .unwrap();
        writeln!(own.file, "body").unwrap();
        assert_eq!(own.path, logs.dir.join("run-2026-12-18T000000Z-3.log"));
        assert!(File::open(&own.path).unwrap().try_lock().is_err());
        let listed = || {
            let mut left: Vec<String> = fs::read_dir(&logs.dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            left.sort();
            left
        };
        let mut want: Vec<String> = foreign.iter().map(|(name, _)| name.to_string()).collect();
        want.extend(
            [
                "run-2020-01-04T000000Z-9.log",
                "run-2020-01-05T000000Z-9.log",
                ".run-2026-12-17T000000Z-6.log",
                ".notes",
                "run-2025-06-01T000000Z-2.log",
                "run-2026-12-18T000000Z-3.log",
            ]
            .map(String::from),
        );
        want.extend((4..=7).map(old));
        want.sort();
        assert_eq!(listed(), want);
        assert_eq!(fs::read_to_string(&own.path).unwrap(), engine("body\n"));
        assert_eq!(fs::read_to_string(&live).unwrap(), engine("live\n"));
        drop(own);
        holder.unlock().unwrap();
        placer.unlock().unwrap();
        let again = logs
            .start("run-2026-12-19T000000Z-4.log", &engine(""))
            .unwrap();
        assert!(!live.exists());
        assert!(!logs.dir.join(old(4)).exists());
        assert!(!placing.exists());
        assert!(logs.dir.join("run-2026-12-18T000000Z-3.log").exists());
        for (name, text) in &foreign {
            assert_eq!(
                &fs::read_to_string(logs.dir.join(name)).unwrap(),
                text,
                "{name}"
            );
        }
        assert!(linked.is_symlink());
        assert_eq!(fs::read_to_string(&outside).unwrap(), engine("outside\n"));
        assert!(folder.is_dir());
        assert!(logs.dir.join(".notes").exists());
        assert!(!started.exists());
        logs.remove("run-2020-01-01T000000Z-9.log", Leftover::Run);
        assert!(logs.dir.join("run-2020-01-01T000000Z-9.log").exists());
        drop(again);
        let file = home.join("file");
        fs::write(&file, "").unwrap();
        let blocked = Logs::in_home(Some(file.into()), "Die").unwrap();
        assert!(blocked.start("run-x.log", "header\n\n").is_err());
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_snapshot_closes_the_last_line_and_a_long_log_keeps_its_header_and_a_bounded_tail() {
        let home = scratch("snapshot");
        let path = home.join("run.log");
        let shot = |text: &str, ending| {
            fs::write(&path, text).unwrap();
            let bytes = snapshot(&File::open(&path).unwrap(), ending).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
            String::from_utf8(bytes).unwrap()
        };
        let header = "aionios-fatal 1\napp: Die\nstarted: 1970-01-01T00:00:00Z\n\n";
        assert_eq!(
            shot(&format!("{header}partial"), Ending::Exit(1)),
            format!("{header}partial\nended: exit 1\n")
        );
        assert_eq!(
            shot(header, Ending::Exit(3)),
            format!("{header}ended: exit 3\n")
        );
        assert_eq!(shot("", Ending::Exit(3)), "ended: exit 3\n");
        let lines: String = (0..40_000).map(|n| format!("line {n:06}\n")).collect();
        let long = format!("{header}{lines}");
        let capped = shot(&long, Ending::Signal(9));
        assert!(capped.len() <= CAP, "{}", capped.len());
        assert!(capped.len() > CAP - CUT, "{}", capped.len());
        assert!(capped.starts_with(header), "{}", &capped[..200]);
        let (marker, tail) = capped[header.len()..].split_once('\n').unwrap();
        let tail = tail.strip_suffix("ended: signal 9\n").unwrap();
        assert!(tail.ends_with("line 039999\n"));
        assert!(long.ends_with(tail));
        assert_eq!(
            marker,
            format!("[{} bytes cut]", long.len() - header.len() - tail.len())
        );
        let headless = shot(&lines, Ending::Exit(1));
        let (marker, tail) = headless.split_once('\n').unwrap();
        let tail = tail.strip_suffix("ended: exit 1\n").unwrap();
        assert_eq!(marker, format!("[{} bytes cut]", lines.len() - tail.len()));
        assert!(lines.ends_with(tail));
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn one_huge_line_keeps_a_bounded_fragment_that_starts_on_a_character() {
        let home = scratch("line");
        let path = home.join("run.log");
        for unit in ["x", "é", "€", "😀"] {
            for pad in 1..5 {
                let header = format!("aionios-fatal 1\n{}\n\n", "p".repeat(pad));
                let line = unit.repeat(300_000 / unit.len());
                fs::write(&path, format!("{header}Error: {line}\n")).unwrap();
                let bytes = snapshot(&File::open(&path).unwrap(), Ending::Exit(1)).unwrap();
                assert!(bytes.len() <= CAP, "{unit} {pad}: {}", bytes.len());
                let text = String::from_utf8(bytes).unwrap();
                let rest = text.strip_prefix(&header).unwrap();
                let (marker, tail) = rest.split_once('\n').unwrap();
                assert!(
                    marker.starts_with('[') && marker.ends_with(" bytes cut]"),
                    "{marker}"
                );
                let fragment = tail.strip_suffix("\nended: exit 1\n").unwrap();
                assert!(
                    fragment.len() > CAP - header.len() - 2 * CUT,
                    "{unit} {pad}"
                );
                assert!(line.ends_with(fragment), "{unit} {pad}");
            }
        }
        fs::remove_dir_all(&home).unwrap();
    }
}
