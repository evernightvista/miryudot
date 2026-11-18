use std::env;
use std::path::PathBuf;

pub const SOURCE_DIR: &str = "/usr/share/miryudot/niri-config";
pub const BACKUP_PREFIX: &str = "miryu-dot-backup-";

/// All directories miryudot works with.
pub struct Paths {
    pub home: PathBuf,
    /// Directory that contains the shipped `niri/` and `noctalia/` folders.
    pub source: PathBuf,
}

impl Paths {
    pub fn from_env() -> Result<Self, String> {
        let home = env::var_os("HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| "HOME is not set".to_string())?;

        Ok(Self::with_root(home, PathBuf::from(SOURCE_DIR)))
    }

    pub fn with_root(home: PathBuf, source: PathBuf) -> Self {
        Self { home, source }
    }

    pub fn niri_source(&self) -> PathBuf {
        self.source.join("niri")
    }

    pub fn noctalia_source(&self) -> PathBuf {
        self.source.join("noctalia")
    }

    pub fn niri_config(&self) -> PathBuf {
        self.home.join(".config/niri")
    }

    pub fn noctalia_state(&self) -> PathBuf {
        self.home.join(".local/state/noctalia")
    }

    pub fn config_dir(&self) -> PathBuf {
        self.home.join(".config")
    }

    /// `~/.config/miryu-dot-backup-<today>`
    pub fn backup_dir(&self) -> PathBuf {
        self.config_dir()
            .join(format!("{BACKUP_PREFIX}{}", today()))
    }
}

/// Local date in `YYYY-MM-DD` form, used for backup directory names.
pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}
