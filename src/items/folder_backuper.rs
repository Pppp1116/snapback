use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{stdin, stdout};
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};

use blake3::Hash;
use encode_macro::Encode;

use crate::io::atomic_writer::AtommicWriter;
use crate::items::backuper::{backup_file, backup_file_to, backup_symlink_to};
use crate::items::find::find_in_backup;
use crate::items::footer::{Footer, Hashed, ItemMetadata};
use crate::items::small_helpers::config::{Config, Initialized};
use crate::items::small_helpers::decoding::Encode;
use crate::items::small_helpers::error::{Result, SnapError};
use crate::items::small_helpers::name::{FileName, Natural};
use crate::items::symlink::Symlink;

#[derive(Hash, PartialEq, Eq, Debug, Encode)]
struct RelativePath(PathBuf);

impl RelativePath {
    pub(crate) fn new(bigger: &Path, smaller: &Path) -> Result<Self> {
        let path = bigger.strip_prefix(smaller)?;

        Ok(Self(path.to_path_buf()))
    }
}

impl Deref for RelativePath {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        self.0.as_path()
    }
}

struct Offset(u64);

#[derive(Debug, Encode)]
enum Entry {
    File {
        path: PathBuf,
        footer: Footer<Hashed>,
    },
    Folder {
        path: PathBuf,
    },
    //Symlink file is header only
    Symlink {
        symlink: Symlink,
    },
}

#[derive(Encode)]
struct FolderData {
    map: HashMap<RelativePath, Entry>,
    metadata: ItemMetadata,
}

impl FolderData {
    pub(self) fn new(path: PathBuf) -> Result<Self> {
        let map = HashMap::new();
        let metadata = ItemMetadata::new(path)?;

        Ok(Self { map, metadata })
    }
}
impl Deref for FolderData {
    type Target = HashMap<RelativePath, Entry>;

    fn deref(&self) -> &Self::Target {
        &self.map
    }
}
impl DerefMut for FolderData {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.map
    }
}

pub(crate) fn extract_folder_metadata(path: &Path) -> Result<ItemMetadata> {
    let mut file = File::open(path.join(FOLDER_METADATA_NAME))?;

    let data = FolderData::decode(&mut file)?;

    Ok(data.metadata)
}

const FOLDER_METADATA_NAME: &str = "folder_metadata.jdklsfjlsddkfaldfkjdfklfjlsjfpohe9jfe";
//TODO: tests use tree etc etc
pub(crate) fn backup_folder(folder_path: &Path, config: &Config<Initialized>) -> Result<()> {
    let backup_dir = config.backup_dir()?;
    let compression_level = config.compression_level();
    let starting_file_name = folder_path.file_name().ok_or(SnapError::InvalidFileName)?;

    let mut stack = vec![folder_path.to_owned()];

    let folder_name = FileName::new(starting_file_name)?.randomize();

    let root_path = backup_dir.join(folder_name);

    let mut result = || -> Result<()> {
        // ????
        fs::create_dir(&root_path)?;

        let mut folder_data = FolderData::new(root_path.clone())?;

        while let Some(folder) = stack.pop() {
            for entry in fs::read_dir(&folder)? {
                let entry = entry?;
                let path = entry.path();

                let relative_path = RelativePath::new(&path, &folder)?;
                let dst = &root_path.join(&*relative_path);

                let file_type = fs::symlink_metadata(&path)?.file_type();

                if file_type.is_dir() {
                    folder_data.insert(relative_path, Entry::Folder { path: path.clone() });
                    stack.push(path);
                } else if file_type.is_file() {
                    let footer = backup_file_to(&path, &config, dst)?;
                    folder_data.insert(relative_path, Entry::File { path, footer });
                } else if file_type.is_symlink() {
                    let symlink = backup_symlink_to(&config, &path, dst)?;

                    folder_data.insert(relative_path, Entry::Symlink { symlink });
                }
            }
        }
        let mut writer = AtommicWriter::new(backup_dir.join(FOLDER_METADATA_NAME))?;
        folder_data.encode(&mut writer)?;

        Ok(())
    };

    match result() {
        Ok(_) => (),
        Err(e) => {
            eprintln!("backup was not successfull {}", e);
            fs::remove_dir_all(&root_path)?;
            return Err(e);
        }
    }
    Ok(())
}

pub(crate) fn restore_folder(name: FileName, config: Config<Initialized>) -> Result<()> {
    let path = find_in_backup(&config.backup_dir()?, &name, stdin().lock(), stdout())?;

    if !path.is_dir() {
        return Err(SnapError::ExpectedFolder);
    }

    let mut paths = vec![path.clone()];

    //TODO: if errors clean the trash
    let mut result = || -> Result<()> {
        while let Some(current_dir) = paths.pop() {
            for entry in fs::read_dir(&path)? {
                let entry = entry?;

                let path = entry.path();
                let file_type = fs::symlink_metadata(&path)?;

                if file_type.is_dir() {
                    paths.push(path.clone().to_path_buf());
                } else if file_type.is_file() {
                    let mut file = File::open(&path)?;

                    let _footer = Footer::restore(&mut file)?;
                } else if file_type.is_symlink() {
                    let symlink = Symlink::read(path)?;
                    symlink.restore()?;
                }
            }
        }
        Ok(())
    };

    match result() {
        Ok(_) => Ok(()),
        Err(e) => {
            eprintln!("Errored trash left at dst. {e}");
            Err(e)
        }
    }
}
