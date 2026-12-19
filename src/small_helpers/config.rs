//! this file defines config and some helper methods
use std::fs::{self, OpenOptions};
use std::io::ErrorKind::NotFound;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::io::atomic_writer::{AtommicWriter, Finalize};
use crate::small_helpers::error::{Result, SnapError};

pub(crate) trait ConfigState {
    type path;
}

#[derive(serde::Deserialize, serde::Serialize, Clone, PartialEq, Eq, Debug)]
pub(crate) struct Unitialized;
#[derive(serde::Deserialize, serde::Serialize, Clone, PartialEq, Eq, Debug)]
pub(crate) struct Initialized;

impl ConfigState for Unitialized {
    type path = Option<PathBuf>;
}
impl ConfigState for Initialized {
    type path = PathBuf;
}

///store config, uses trait config state pattern
///to define init vs uninit
#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Eq, Debug)]
pub(crate) struct Config<State: ConfigState = Unitialized> {
    backup_path: State::path,
}

pub(crate) const APP_NAME: &str = env!("CARGO_PKG_NAME");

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

        Ok(Config { backup_path: path })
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

    fn set_backup_path_to_inner(
        &mut self,
        path: impl AsRef<Path>,
        settings_path: impl AsRef<Path>,
    ) -> Result<()> {
        let path = path.as_ref();
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(settings_path)?;

        let mut settings = Config::<Initialized> {
            backup_path: path.into(),
        };
        let serialized = toml::to_string_pretty(&settings)?;

        file.write_all(serialized.as_bytes())?;

        std::mem::swap(self, &mut settings);

        Ok(())
    }
    pub(crate) fn save(&mut self) -> Result<()> {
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
    pub(crate) fn new_testing(path: impl Into<PathBuf>) -> Self {
        Config::<Initialized> {
            backup_path: path.into(),
        }
    }
}

fn get_settings_path() -> Result<PathBuf> {
    let home = std::env::home_dir().ok_or(SnapError::Custom("no home detected"))?;
    Ok(home.join(".config").join(APP_NAME))
}

#[cfg(test)]
mod tests {
    use crate::Config;

    #[test]
    fn config_test() {
        color_backtrace::install();
        let dir = tempfile::tempdir().unwrap();
        let settings_path = dir.path().join("settings");
        let backup_path = dir.path().join("backup");
        let fbackup_path = dir.path().join("future");
        let mut config = Config::open_inner(settings_path.clone(), || Ok(&backup_path)).unwrap();
        let old_config = config.clone();

        config
            .set_backup_path_to_inner(fbackup_path, &settings_path)
            .unwrap();

        //check if  config change really works
        assert_ne!(old_config, config);
    }
}
