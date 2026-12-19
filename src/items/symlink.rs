use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

use encode_macro::Encode;

use crate::io::atomic_writer::AtommicWriter;
use crate::small_helpers::decoding::Encode;
use crate::small_helpers::error::Result;

//The way to handle simlinks, it's copying its link,
//not the actual files that it points to.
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
        self.encode(&mut writer)
    }

    pub(crate) fn read(path: impl AsRef<Path>) -> Result<Self> {
        let mut file = File::open(path.as_ref())?;
        Symlink::decode(&mut file)
    }
    fn restore(path: impl AsRef<Path>) -> Result<()> {
        let symlink = Symlink::read(path)?;
        let mut dst = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&symlink.path)?;
        symlink.encode(&mut dst)
    }
    pub(crate) fn link(&self) -> &Path {
        &self.link
    }
}

//impl mannually bcs we only care about the pointed dst
impl PartialEq for Symlink {
    fn eq(&self, other: &Self) -> bool {
        self.link == other.link
    }
    fn ne(&self, other: &Self) -> bool {
        self.link != other.link
    }
}
impl Eq for Symlink {}
