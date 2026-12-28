use std::fs;
use std::path::PathBuf;

use tempfile::{TempDir, tempdir};

use crate::items::small_helpers::error::Result;

pub(crate) struct FileSystem {
    tempdir: TempDir,
    pub(crate) backup: PathBuf,
    pub(crate) src: PathBuf,
}

impl FileSystem {
    pub(crate) fn new() -> Result<Self> {
        let tmpdir = tempfile::tempdir()?;
        let backup = tmpdir.path().join("backup");
        let src = tmpdir.path().join("src");
        fs::create_dir(&backup)?;
        fs::create_dir(&src)?;

        Ok(Self {
            tempdir: tmpdir,
            src,
            backup,
        })
    }
}
