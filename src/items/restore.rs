use std::fs::{self, File};
use std::io::{stdin, stdout};
use std::path::Path;

use crate::find_in_backup;
use crate::items::footer::Footer;
use crate::items::small_helpers::config::{Config, Initialized};
use crate::items::small_helpers::error::{Result, SnapError};
use crate::items::small_helpers::name::FileName;
use crate::items::symlink::Symlink;

pub(crate) fn restore_file(config: &Config<Initialized>, name: &FileName) -> Result<()> {
    let dir = config.backup_dir()?;

    //find the file
    let path = find_in_backup(dir, name, stdin().lock(), stdout())?;

    let file_type = fs::symlink_metadata(&path)?.file_type();
    //error if not file
    if !file_type.is_file() {
        return Err(SnapError::ExpectedFile(path.into()));
    }

    let mut file = File::open(path)?;

    //restore footer
    let _ = Footer::restore(&mut file)?;

    Ok(())
}
pub(crate) fn restore_symlink(config: &Config<Initialized>, name: &FileName) -> Result<()> {
    let backup_path = config.backup_dir()?;
    let file = find_in_backup(backup_path, name, stdin().lock(), stdout())?;

    let symlink = Symlink::read(file)?;
    symlink.restore()?;

    Ok(())
}
