use crate::Dev;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

pub const LAST: &str = "last-run.aion";
pub const PREVIOUS: &str = "previous-run.aion";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Off {
    NoHome,
    App,
    Create(io::ErrorKind),
}

impl fmt::Display for Off {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Off::NoHome => write!(f, "HOME is not set, so there is no folder to keep runs in"),
            Off::App => write!(f, "the app name is not a single folder name"),
            Off::Create(kind) => write!(f, "the last-run folder cannot be created: {kind}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeepError {
    Empty,
    Write(io::ErrorKind),
    Lock(io::ErrorKind),
    Rotate(io::ErrorKind),
    Publish(io::ErrorKind),
    Unsynced(io::ErrorKind),
}

impl fmt::Display for KeepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kept = "the last run on disk is unchanged";
        match self {
            KeepError::Empty => write!(f, "the replay is empty; {kept}"),
            KeepError::Write(kind) => write!(f, "the replay could not be written ({kind}); {kept}"),
            KeepError::Lock(kind) => write!(
                f,
                "the last-run folder could not be locked against another keep ({kind}); {kept}"
            ),
            KeepError::Rotate(kind) => {
                write!(f, "the last run could not be set aside ({kind}); {kept}")
            }
            KeepError::Publish(kind) => {
                write!(
                    f,
                    "the new run could not replace the last run ({kind}); {kept}"
                )
            }
            KeepError::Unsynced(kind) => write!(
                f,
                "the new run replaced the last run, but its folder could not be synced ({kind}), so a power loss may undo it"
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub last: PathBuf,
    pub previous: Option<PathBuf>,
}

#[cfg(feature = "dev")]
#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
}

#[cfg(not(feature = "dev"))]
#[derive(Debug)]
pub struct Store {
    dev: Dev,
}

#[cfg(feature = "dev")]
mod live {
    use super::*;
    use std::fs::{self, File};
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    #[cfg(target_os = "macos")]
    fn in_home(home: Option<std::ffi::OsString>, app: &str) -> Result<PathBuf, Off> {
        let home = home.filter(|h| !h.is_empty()).ok_or(Off::NoHome)?;
        let mut parts = Path::new(app).components();
        if !matches!(parts.next(), Some(std::path::Component::Normal(_))) || parts.next().is_some()
        {
            return Err(Off::App);
        }
        Ok(PathBuf::from(home)
            .join("Library/Application Support")
            .join(app)
            .join("Dev"))
    }

    fn part(dir: &Path, stem: &str) -> PathBuf {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        dir.join(format!(".{stem}.{}.{n}.part", std::process::id()))
    }

    fn fill(mut file: File, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn set_aside(dir: &Path, last: &Path, previous: &Path) -> io::Result<bool> {
        let link = part(dir, "previous-run");
        match fs::hard_link(last, &link) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            linked => linked?,
        }
        fs::rename(&link, previous).inspect_err(|_| {
            let _ = fs::remove_file(&link);
        })?;
        match fs::remove_file(&link) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
            removed => removed.map(|()| true),
        }
    }

    impl Store {
        pub fn at(_: Dev, dir: impl Into<PathBuf>) -> Result<Store, Off> {
            let dir = dir.into();
            fs::create_dir_all(&dir).map_err(|e| Off::Create(e.kind()))?;
            Ok(Store { dir })
        }

        #[cfg(target_os = "macos")]
        pub fn open(dev: Dev, app: &str) -> Result<Store, Off> {
            Store::at(dev, in_home(std::env::var_os("HOME"), app)?)
        }

        pub fn dir(&self) -> &Path {
            &self.dir
        }

        pub fn keep(&self, replay: &[u8]) -> Result<Kept, KeepError> {
            if replay.is_empty() {
                return Err(KeepError::Empty);
            }
            let last = self.dir.join(LAST);
            let previous = self.dir.join(PREVIOUS);
            let fresh = part(&self.dir, "last-run");
            let file = File::create_new(&fresh).map_err(|e| KeepError::Write(e.kind()))?;
            let abandon = |e: io::Error| {
                let _ = fs::remove_file(&fresh);
                e.kind()
            };
            fill(file, replay).map_err(|e| KeepError::Write(abandon(e)))?;
            let folder = File::open(&self.dir)
                .and_then(|folder| folder.lock().map(|()| folder))
                .map_err(|e| KeepError::Lock(abandon(e)))?;
            let rotated = set_aside(&self.dir, &last, &previous)
                .map_err(|e| KeepError::Rotate(abandon(e)))?;
            fs::rename(&fresh, &last).map_err(|e| KeepError::Publish(abandon(e)))?;
            folder
                .sync_all()
                .map_err(|e| KeepError::Unsynced(e.kind()))?;
            Ok(Kept {
                last,
                previous: rotated.then_some(previous),
            })
        }
    }
}

#[cfg(not(feature = "dev"))]
impl Store {
    pub fn at(dev: Dev, _: impl Into<PathBuf>) -> Result<Store, Off> {
        match dev {}
    }

    #[cfg(target_os = "macos")]
    pub fn open(dev: Dev, _: &str) -> Result<Store, Off> {
        match dev {}
    }

    pub fn dir(&self) -> &Path {
        match self.dev {}
    }

    pub fn keep(&self, _: &[u8]) -> Result<Kept, KeepError> {
        match self.dev {}
    }
}
