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
    ///used to create [`Symlink`] from a normal fs::symlink
    pub(crate) fn new(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        let link = fs::read_link(&path)?;

        Ok(Self { link, path })
    }
    //used to save [`Symlink`] to a file
    // it is atomic
    pub(crate) fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        let mut writer = AtommicWriter::new(path.as_ref())?;
        self.encode(&mut writer)
    }

    ///used to read from already existing but saved [`Symlink`]
    pub(crate) fn read(path: impl AsRef<Path>) -> Result<Self> {
        let mut file = File::open(path.as_ref())?;
        Symlink::decode(&mut file)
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
