use std::fs::{self, File};
use std::path::{Path, PathBuf};

use encode_macro::Encode;

use crate::io::atomic_writer::{AtommicWriter, Finalize};
use crate::small_helpers::decoding::Encode;
use crate::small_helpers::error::Result;

#[derive(Encode)]
pub(crate) struct Symlink {
    link: PathBuf,
    path: PathBuf,
}

impl Symlink {
    pub(crate) fn new(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        let link = fs::read_link(&path)?;

        Ok(Self { link, path })
    }
    pub(crate) fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        let mut writer = AtommicWriter::new(path.as_ref())?;
        self.encode(&mut writer)?;
        writer.finalize()
    }

    fn read(path: impl AsRef<Path>) -> Result<Self> {
        let mut file = File::open(path.as_ref())?;
        Symlink::decode(&mut file)
    }
    fn restore(path: impl AsRef<Path>) -> Result<()> {
        let symlink = Symlink::read(path)?;
        std::os::unix::fs::symlink(&symlink.link, &symlink.path)?;
        Ok(())
    }
    pub(crate) fn link(&self) -> &Path {
        &self.link
    }
}
