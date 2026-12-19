use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::hash::Hasher;
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use std::random::{Rng, SystemRng};

use blake3::Hash;

use crate::small_helpers::error::SnapError::InvalidFileName;
use crate::small_helpers::error::{Result, SnapError};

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
    return Err(InvalidFileName);
}

pub(crate) const SUFFIX_SIZE: usize = 8;
/// joins to the filename a randomized ammount of bytes
pub(crate) fn unique_path(path: impl AsRef<Path>) -> Result<PathBuf> {
    let path = path.as_ref();

    let bytes = random_bytes::<SUFFIX_SIZE>();

    let suffix = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();

    let mut name = path
        .file_name()
        .ok_or(SnapError::InvalidFileName)?
        .to_os_string();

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

pub(crate) trait Strip {
    fn strip_prefix(&self) -> &Self;
}
impl Strip for OsStr {
    fn strip_prefix(&self) -> &Self {
        let bytes = self.as_encoded_bytes();
        let suffix_len = 1 + SUFFIX_SIZE * 2;
        let Some(name_len) = bytes.len().checked_sub(suffix_len) else {
            return self;
        };
        let (name, suffix) = bytes.split_at(name_len);
        if !name.is_empty() && suffix[0] == b'-' && suffix[1..].iter().all(u8::is_ascii_hexdigit) {
            return self.slice_encoded_bytes(..name_len);
        }
        self
    }
}
