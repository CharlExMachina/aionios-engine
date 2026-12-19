use super::VSync;
use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug)]
pub struct Settings {
    path: Option<PathBuf>,
    choice: Option<VSync>,
    warning: Option<String>,
}

impl Settings {
    pub fn valid_app_id(app_id: &str) -> bool {
        !matches!(app_id, "" | "." | "..")
            && app_id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
    }

    pub fn open(app_id: &str) -> Self {
        Self::load(directory().and_then(|root| location(&root, app_id)))
    }

    fn load(path: io::Result<PathBuf>) -> Self {
        let mut state = Self {
            path: None,
            choice: None,
            warning: None,
        };
        match path.and_then(|path| read(&path).map(|choice| (path, choice))) {
            Ok((path, choice)) => {
                state.path = Some(path);
                state.choice = choice;
            }
            Err(e) => state.warning = Some(format!("VSync preference unavailable: {e}")),
        }
        state
    }

    pub fn vsync(&self) -> VSync {
        self.choice.unwrap_or_default()
    }

    pub fn warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }

    pub fn adopt_vsync(&mut self, earlier: VSync) -> bool {
        if self.choice.is_some() || self.path.is_none() {
            return false;
        }
        self.set_vsync(earlier);
        true
    }

    pub fn set_vsync(&mut self, value: VSync) {
        self.choice = Some(value);
        if let Some(path) = &self.path {
            self.warning = save(path, value)
                .err()
                .map(|e| format!("VSync preference not saved: {e}"));
        }
    }
}

fn directory() -> io::Result<PathBuf> {
    #[cfg(target_os = "linux")]
    if let Some(dir) = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|d| d.is_absolute())
    {
        return Ok(dir);
    }
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|d| d.is_absolute())
        .ok_or_else(|| io::Error::other("No home directory"))?;
    Ok(home.join(if cfg!(target_os = "macos") {
        "Library/Application Support"
    } else {
        ".config"
    }))
}

fn location(root: &Path, app_id: &str) -> io::Result<PathBuf> {
    if !Settings::valid_app_id(app_id) {
        return Err(io::Error::other("Invalid game ID"));
    }
    Ok(root.join("Aionios").join(app_id).join("vsync"))
}

fn read(path: &Path) -> io::Result<Option<VSync>> {
    match fs::read_to_string(path) {
        Ok(s) => match s.trim() {
            "on" => Ok(Some(VSync::On)),
            "off" => Ok(Some(VSync::Off)),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Expected on or off",
            )),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

static WRITES: AtomicU64 = AtomicU64::new(0);

fn save(path: &Path, value: VSync) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let serial = WRITES.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("{}.{serial}", std::process::id()));
    let mut file = File::create_new(&tmp)?;
    let result = file
        .write_all(if value.enabled() { b"on\n" } else { b"off\n" })
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_migrated_explicit_and_unreadable_choices() {
        let root = env::temp_dir().join(format!("aion-display-{}", std::process::id()));
        let file = location(&root, "game.one").unwrap();
        let open = || Settings::load(Ok(file.clone()));
        let mut first = open();
        assert_eq!(first.vsync(), VSync::Off);
        assert!(!file.exists());
        assert!(first.adopt_vsync(VSync::On));
        assert_eq!(open().vsync(), VSync::On);
        assert_eq!(
            Settings::load(location(&root, "game.two")).vsync(),
            VSync::Off
        );
        first.set_vsync(VSync::Off);
        let mut saved = open();
        assert!(!saved.adopt_vsync(VSync::On));
        assert_eq!(saved.vsync(), VSync::Off);
        fs::write(&file, "unexpected").unwrap();
        let mut unreadable = open();
        assert!(!unreadable.adopt_vsync(VSync::On));
        unreadable.set_vsync(VSync::On);
        assert!(unreadable.warning().is_some());
        assert_eq!(unreadable.vsync(), VSync::On);
        assert_eq!(fs::read_to_string(file).unwrap(), "unexpected");
        for id in ["", ".", "..", "a/b", "/root"] {
            assert!(location(&root, id).is_err());
        }
        fs::remove_dir_all(root).unwrap();
    }
}
