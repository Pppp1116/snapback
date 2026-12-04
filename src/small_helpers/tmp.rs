use std::fs::{self, File, OpenOptions};
use std::hash::Hasher;
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use std::random::{Rng, SystemRng};

use blake3::Hash;
use clap::builder::OsStr;

use crate::small_helpers::error::SnapEror::InvalidFileName;
use crate::small_helpers::error::{Result, SnapEror};

#[inline]
pub(crate) fn tmp_path(dst: &Path) -> Result<PathBuf> {
    let bytes = random_bytes::<16>();
    let name = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();

    let path = dst.with_file_name(format!(".{name}.tmp"));

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    File::create_new(&path)?;
    Ok(path)
}

pub(crate) fn validate_file_name(name: &str) -> Result<()> {
    if !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\0')
        && name.len() <= 255
    {
        return Ok(());
    }
    return Err(InvalidFileName(name.into()));
}

/// joins to the filename a randomized ammount of bytes
pub(crate) fn unique_path(path: impl AsRef<Path>) -> Result<PathBuf> {
    let path = path.as_ref();

    let bytes = random_bytes::<8>();

    let suffix = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();

    let mut name = path.file_name().ok_or(SnapEror::EmptyPath)?.to_os_string();

    name.push("-");
    name.push(suffix);

    Ok(path.join(name))
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut random = SystemRng;
    let mut size = [0u8; N];
    random.fill_bytes(&mut size);
    size
}
