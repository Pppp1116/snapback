use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

#[cfg(test)]
use bolero::TypeGenerator;
#[cfg(test)]
use bolero::generator::*;
use encode_macro::Encode;

use crate::io::atomic_writer::{AtommicWriter, Finalize};
use crate::small_helpers::decoding::Encode;
use crate::small_helpers::error::{Result, SnapEror};
use crate::small_helpers::time::Time;

pub(super) const MANIFEST_NAME: &str = ".snapback-manifest";

#[derive(Debug, Encode, PartialEq, Eq)]
pub(super) enum Entry {
    File(blake3::Hash),
    Folder,
    Symlink(PathBuf),
}

#[derive(Default, Encode)]
pub(super) struct Manifest(BTreeMap<PathBuf, Entry>);

impl Manifest {
    pub(super) fn extract(folder: &Path) -> Result<Self> {
        Self::decode(&mut File::open(folder.join(MANIFEST_NAME))?)
    }

    pub(super) fn get(&self, path: &Path) -> Option<&Entry> {
        self.0.get(path)
    }

    pub(super) fn insert(&mut self, path: PathBuf, entry: Entry) {
        self.0.insert(path, entry);
    }

    pub(super) fn save(&self, folder: &Path) -> Result<()> {
        let mut writer = AtommicWriter::new(folder.join(MANIFEST_NAME))?;
        self.encode(&mut writer)?;
        writer.finalize()
    }
}

//Metadata related to an File
#[derive(Debug, Encode, PartialEq, Eq, Clone)]
#[cfg_attr(test, derive(TypeGenerator))]
struct ItemMetadata {
    #[cfg_attr(test, generator(produce::<String>().map_gen(PathBuf::from)))]
    path: PathBuf,
    time: Time,
}

impl ItemMetadata {
    pub(crate) fn new(path: impl Into<PathBuf>) -> Result<Self> {
        let time = Time::new()?;
        let path = path.into();

        if path.is_empty() {
            return Err(SnapEror::EmptyPath);
        }

        Ok(Self {
            path: path.into(),
            time,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::items::metadata::ItemMetadata;
    use crate::small_helpers::decoding::Encode;
    use crate::small_helpers::time::Time;

    #[test]
    fn derive_macro() {
        let path = Path::new("banana/vanana");
        let meta = ItemMetadata {
            path: path.to_path_buf(),
            time: Time::new().unwrap(),
        };
        let mut vec = Vec::new();
        meta.encode(&mut vec).unwrap();

        let from_b = ItemMetadata::decode(&mut vec.as_slice()).unwrap();
        assert_eq!(meta, from_b)
    }
}
