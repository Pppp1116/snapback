use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};

use blake3::Hash;

use crate::items::footer::{Footer, Hashed};
use crate::items::small_helpers::config::{Config, Initialized};
use crate::items::small_helpers::error::{Result, SnapError};
use crate::items::small_helpers::name::{FileName, Natural};
use crate::items::symlink::Symlink;

pub(crate) fn backup_file(file_path: &Path, config: &Config<Initialized>) -> Result<()> {
    let backup_dir = config.backup_dir()?;
    let level = config.compression_level();

    //get the natural file name from path, and randomize it
    let file_name = FileName::<Natural>::try_from(file_path)?.randomize();

    //create footer
    let footer = Footer::new(file_path.to_path_buf())?;

    //save footer
    footer.create(level, &backup_dir.join(file_name))?;

    Ok(())
}
pub(crate) fn read_file_footer(file_path: &Path) -> Result<Footer<Hashed>> {
    let footer = Footer::read(file_path)?;
    Ok(footer)
}
pub(crate) fn backup_file_to(
    file_path: &Path,
    config: &Config<Initialized>,
    dst: &Path,
) -> Result<Footer<Hashed>> {
    let level = config.compression_level();

    //get the natural file name from path, and randomize it
    let file_name = FileName::<Natural>::try_from(dst)?.randomize();

    //create footer
    let footer = Footer::new(file_path.to_path_buf())?;

    //save footer
    let footer = footer.create(level, &dst.with_file_name(file_name))?;

    Ok(footer)
}

pub(crate) fn backup_symlink(config: &Config<Initialized>, src: &Path) -> Result<()> {
    let backup = config.backup_dir()?;
    backup_symlink_to(
        config,
        src,
        &backup.join(src.file_name().ok_or(SnapError::InvalidFileName)?),
    )?;
    Ok(())
}
pub(crate) fn backup_symlink_to(
    config: &Config<Initialized>,
    src: &Path,
    dst: &Path,
) -> Result<Symlink> {
    //read file_name normal and convert to random
    let file_name = FileName::new(src.file_name().ok_or(SnapError::InvalidFileName)?)?.randomize();

    let symlink = Symlink::new(src.to_path_buf())?;

    symlink.save(dst.with_file_name(&file_name))?;

    Ok(symlink)
}

pub(crate) fn read_symlink(path: &Path) -> Result<Symlink> {
    Symlink::read(path)
}
//From here On is
struct Offset(u64);

enum FolderEntry {
    File {
        offset: Offset,
        path: PathBuf,
        hash: Hash,
    },
    Folder {
        path: PathBuf,
    },
    Symlink {
        symlink: Symlink,
    },
}

#[cfg(test)]
mod tests {
    use std::fs::OpenOptions;
    use std::io::Write;

    use super::*;
    use crate::items::restore::restore_symlink;
    use crate::items::small_helpers::test::FileSystem;
    use crate::restore_file;

    #[test]
    fn file_round_trip() {
        bolero::check!()
            .with_type::<Vec<u8>>()
            .for_each(|data| -> Result<()> {
                let filesystem = FileSystem::new()?;
                let config = Config::new_testing(filesystem.backup, 3);
                let file_name = FileName::new("banana")?;
                let path = filesystem.src.join(&file_name);

                fs::write(&path, data)?;
                backup_file(&path, &config)?;

                fs::remove_file(&path)?;
                restore_file(&config, &file_name)?;

                assert_eq!(fs::read(&path)?, *data);

                Ok(())
            });
    }

    fn symlink_round_trip() {
        bolero::check!()
            .with_type::<Vec<u8>>()
            .cloned()
            .for_each(|contents| -> Result<()> {
                let file_systme = FileSystem::new()?;
                let config = Config::new_testing(file_systme.backup, 3);
                let src = file_systme.src;
                let file_path = src.join("file");
                let mut file = OpenOptions::new()
                    .create(true)
                    .write(true)
                    .read(true)
                    .open(&file_path)?;
                file.write_all(&contents)?;

                let file_name = FileName::new("symlink")?;
                let symlink_path = src.join(&file_name);

                std::os::unix::fs::symlink(&symlink_path, &file_path)?;

                //backup symlik and store original
                let original = Symlink::read(&symlink_path)?;
                backup_symlink(&config, &symlink_path)?;

                fs::remove_file(&symlink_path)?;

                restore_symlink(&config, &file_name)?;

                if symlink_path.exists() {
                    panic!();
                }

                let restored_sym = Symlink::read(symlink_path)?;

                assert_eq!(original, restored_sym);

                Ok(())
            });
    }
}
