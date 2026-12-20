//! this file defines config and some helper methods
use std::cell::Cell;
use std::fs::{self, OpenOptions};
use std::io::ErrorKind::NotFound;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::io::atomic_writer::{AtommicWriter, Finalize};
use crate::small_helpers::error::{Result, SnapError};

pub(crate) trait ConfigState {
    type Path;
    type CompressionLevel;
}

#[derive(serde::Deserialize, serde::Serialize, Clone, PartialEq, Eq, Debug)]
pub(crate) struct Unitialized;
#[derive(serde::Deserialize, serde::Serialize, Clone, PartialEq, Eq, Debug)]
pub(crate) struct Initialized;

impl ConfigState for Unitialized {
    type Path = Option<PathBuf>;
    type CompressionLevel = Option<i32>;
}

impl ConfigState for Initialized {
    type Path = PathBuf;
    type CompressionLevel = Cell<i32>;
}

///store config, uses trait config state pattern
///to define init vs uninit
#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Eq, Debug)]
pub(crate) struct Config<State: ConfigState = Unitialized> {
    backup_path: State::Path,
    compression_level: State::CompressionLevel,
}

pub(crate) const APP_NAME: &str = env!("CARGO_PKG_NAME");
pub(crate) const MIN_COMPRESSION_LEVEL: i32 = -131072;
pub(crate) const MAX_COMPRESSION_LEVEL: i32 = 22;

impl Config<Unitialized> {
    fn open_inner<T: Into<PathBuf>>(
        settings_path: impl AsRef<Path>,
        if_no_path: impl FnOnce() -> Result<T>,
    ) -> Result<Config<Initialized>> {
        let mut file = match OpenOptions::new()
            .read(true)
            .write(true)
            .create(false)
            .open(settings_path.as_ref())
        {
            Err(e) if e.kind() == NotFound => OpenOptions::new()
                .create(true)
                .read(true)
                .truncate(true)
                .write(true)
                .open(&settings_path),
            Err(e) => Err(e),
            Ok(e) => Ok(e),
        }?;

        let mut data = Vec::new();
        file.read_to_end(&mut data)?;

        let settings = toml::from_slice::<Config<Unitialized>>(&data)?;

        let path = match settings.backup_path {
            Some(path) => path,
            None => if_no_path()?.into(),
        };

        // Protect against out-of-range values in manually edited settings.
        let level = settings
            .compression_level
            .unwrap_or(10)
            .clamp(MIN_COMPRESSION_LEVEL, MAX_COMPRESSION_LEVEL);

        Ok(Config {
            backup_path: path,
            compression_level: Cell::new(level),
        })
    }
    pub(crate) fn open() -> Result<Config<Initialized>> {
        let settings_path = get_settings_path()?;
        Config::open_inner(settings_path, ask_backup_path)
    }
}

impl Config<Initialized> {
    pub(crate) fn backup_path(&self) -> Result<&Path> {
        if !self.backup_path.exists() {
            fs::create_dir_all(&self.backup_path)?;
        }
        Ok(&self.backup_path)
    }
    // Auto saves config
    pub(crate) fn set_backup_path_to(&mut self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let path = fs::canonicalize(path)?;

        if !path.is_dir() {
            let file_type = path.metadata()?.file_type();
            return Err(SnapError::ExpectedFolder(file_type));
        }

        let settings_path = get_settings_path()?;
        self.set_backup_path_to_inner(path, settings_path)
    }
    pub(crate) fn compression_level(&self) -> i32 {
        self.compression_level.get()
    }
    /// Saves a compression level validated by the CLI.
    pub(crate) fn set_compression_level(&self, to: i32) -> Result<()> {
        self.compression_level.replace(to);
        self.save()
    }

    fn set_backup_path_to_inner(
        &mut self,
        path: impl AsRef<Path>,
        settings_path: impl AsRef<Path>,
    ) -> Result<()> {
        let path = path.as_ref();
        let mut file = AtommicWriter::new(settings_path.as_ref())?;

        let mut settings = Config::<Initialized> {
            backup_path: path.into(),
            compression_level: Cell::new(self.compression_level.get()),
        };
        let serialized = toml::to_string_pretty(&settings)?;

        file.commit(serialized.as_bytes())?;
        file.finalize()?;

        std::mem::swap(self, &mut settings);

        Ok(())
    }
    pub(crate) fn save(&self) -> Result<()> {
        let settings_path = get_settings_path()?;
        let mut writer = AtommicWriter::new(settings_path)?;
        let serialized = toml::to_string_pretty(&self)?;

        writer.commit(serialized.as_bytes())?;
        writer.finalize()?;

        Ok(())
    }
}

fn ask_backup_path() -> Result<PathBuf> {
    loop {
        let mut answer = String::new();
        println!("what is the backup path you wish to use?");
        io::stdin().read_line(&mut answer)?;

        let answer = answer.trim();

        let path = PathBuf::from(answer);
        match fs::create_dir_all(&path) {
            Ok(_) => (),
            Err(e) => {
                println!("{}", e);
                continue;
            }
        };
        return Ok(path);
    }
}
#[cfg(test)]
impl Config<Initialized> {
    pub(crate) fn new_testing(path: impl Into<PathBuf>, level: i32) -> Self {
        Config::<Initialized> {
            backup_path: path.into(),
            compression_level: Cell::new(level),
        }
    }
}

fn get_settings_path() -> Result<PathBuf> {
    let home = std::env::home_dir().ok_or(SnapError::Custom("no home detected"))?;
    Ok(home.join(".config").join(APP_NAME))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use crate::Config;

    #[test]
    fn config_test() {
        color_backtrace::install();
        let dir = tempfile::tempdir().unwrap();
        let settings_path = dir.path().join("settings");
        let backup_path = dir.path().join("backup");
        let fbackup_path = dir.path().join("future");
        let mut config = Config::open_inner(settings_path.clone(), || Ok(&backup_path)).unwrap();
        assert_eq!(config.backup_path().unwrap(), backup_path);
        assert_eq!(config.compression_level(), 10);

        config
            .set_backup_path_to_inner(&fbackup_path, &settings_path)
            .unwrap();

        assert_eq!(config.backup_path().unwrap(), fbackup_path);
        let reopened = Config::open_inner::<PathBuf>(&settings_path, || {
            panic!("backup path should already be configured")
        })
        .unwrap();
        assert_eq!(config, reopened);
    }

    #[test]
    fn compression_level_from_settings() {
        let dir = tempfile::tempdir().unwrap();
        let settings_path = dir.path().join("settings");

        for (level, expected) in [
            (None, 10),
            (Some(0), 0),
            (Some(-5), -5),
            (Some(7), 7),
            (Some(-131072), -131072),
            (Some(22), 22),
            (Some(i32::MIN), -131072),
            (Some(i32::MAX), 22),
        ] {
            let mut settings = String::from("backup_path = 'backup'\n");
            if let Some(level) = level {
                settings.push_str(&format!("compression_level = {level}\n"));
            }
            fs::write(&settings_path, settings).unwrap();

            let config = Config::open_inner::<PathBuf>(&settings_path, || {
                panic!("backup path should already be configured")
            })
            .unwrap();

            assert_eq!(config.backup_path, PathBuf::from("backup"));
            assert_eq!(config.compression_level(), expected, "level {level:?}");
        }
    }

    #[test]
    fn compression_level_survives_backup_path_change() {
        let dir = tempfile::tempdir().unwrap();
        let settings_path = dir.path().join("settings");
        let backup_path = dir.path().join("backup");
        let future_path = dir.path().join("future");
        let mut config = Config::new_testing(&backup_path, 7);

        config
            .set_backup_path_to_inner(&future_path, &settings_path)
            .unwrap();

        assert_eq!(config.compression_level(), 7);
        assert_eq!(config.backup_path().unwrap(), future_path);
        let reopened = Config::open_inner::<PathBuf>(&settings_path, || {
            panic!("backup path should already be configured")
        })
        .unwrap();
        assert_eq!(config, reopened);
    }
}
