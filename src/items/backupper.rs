use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, stdin};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use blake3::Hash;
use encode_macro::Encode;

use crate::io::atomic_writer::{AtommicWriter, Finalize};
use crate::io::hash_reader::HashReader;
use crate::items::footer::{Footer, ItemMetadata};
use crate::items::symlink::Symlink;
use crate::small_helpers::config::{self, Config, Initialized};
use crate::small_helpers::decoding::Encode;
use crate::small_helpers::error::{Result, SnapError};
use crate::small_helpers::name::FileName;
use crate::small_helpers::tmp::{Strip, validate_file_name};

fn find_in_backup(backup_path: &Path, name: &FileName) -> Result<PathBuf> {
    let path = backup_path.join(name);

    if !path.exists() {
        return Err(SnapError::DestinationDoesntExist(path));
    }

    Ok(path)
}

fn append_random_bytes(){

}

fn backup_file(current_path: &Path, backup_path: &Path) {
    let file_name = FileName::try_from(current_path);

}
