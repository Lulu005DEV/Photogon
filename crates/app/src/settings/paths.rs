//! Where Photogon keeps its settings and its recovery files.

use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    dir: PathBuf,
    /// Trained models: large, and of no use on another computer.
    models: PathBuf,
    /// Something the user should be told at start-up (the old settings could
    /// not be copied).
    note: Option<String>,
}

impl Config {
    pub fn in_dir(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        Self {
            models: dir.join("models"),
            dir,
            note: None,
        }
    }

    /// `PHOTOGON_CONFIG_DIR` if set, else `%APPDATA%\Photogon` on Windows, else
    /// `$XDG_CONFIG_HOME/photogon`, `~/Library/Application Support/Photogon` on
    /// a Mac, or `~/.config/photogon`. `None` if there is no
    /// sensible place, in which case nothing is saved. Models go to
    /// `%LOCALAPPDATA%\Photogon\models`, or beside the settings; with
    /// `PHOTOGON_CONFIG_DIR`, `PHOTOGON_MODELS_DIR` can name another folder.
    pub fn from_environment() -> Option<Self> {
        Self::from_vars(&|name| std::env::var_os(name).filter(|v| !v.is_empty()))
    }

    /// `from_environment` with the variables passed in, so a test can give it
    /// any set of them.
    pub fn from_vars(var: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> Option<Self> {
        if let Some(explicit) = var("PHOTOGON_CONFIG_DIR") {
            let mut own = Self::in_dir(explicit);
            if let Some(models) = var("PHOTOGON_MODELS_DIR") {
                own.models = models.into();
            }
            return Some(own);
        }
        let dir = if let Some(appdata) = var("APPDATA") {
            PathBuf::from(appdata).join("Photogon")
        } else if let Some(xdg) = var("XDG_CONFIG_HOME") {
            PathBuf::from(xdg).join("photogon")
        } else if cfg!(target_os = "macos") {
            PathBuf::from(var("HOME")?).join("Library/Application Support/Photogon")
        } else {
            PathBuf::from(var("HOME")?).join(".config").join("photogon")
        };
        let note = super::legacy::old_dir(var).and_then(|old| {
            super::legacy::migrate(&old, &dir).err().map(|e| {
                format!(
                    "The settings from the old folder {} could not be copied ({e}). \
                     They are still there; Photogon will try again next time.",
                    old.display()
                )
            })
        });
        let local = var("LOCALAPPDATA").filter(|_| var("APPDATA").is_some());
        let models = local.map_or_else(|| dir.clone(), |l| PathBuf::from(l).join("Photogon"));
        Some(Self {
            models: models.join("models"),
            dir,
            note,
        })
    }

    /// A problem to report once the window is up.
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub fn dir(&self) -> &PathBuf {
        &self.dir
    }

    pub fn models_dir(&self) -> &PathBuf {
        &self.models
    }

    pub fn settings_file(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    /// Autosaved copies of open documents, offered again after a crash.
    pub fn recovery_dir(&self) -> PathBuf {
        self.dir.join("recovery")
    }
}
