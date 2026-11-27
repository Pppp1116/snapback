use blake3::Hash;

use crate::small_helpers::error::{Result, SnapEror};
use std::fs::File;
use std::hash::Hasher;
use std::io::{Seek, Write};
use std::path::Path;
use std::{
    fs::OpenOptions,
    io::BufWriter,
    path::PathBuf,
    random::{Rng, SystemRng},
};

#[inline]
pub fn tmp_path(dst: &Path) -> PathBuf {
    let mut rng = SystemRng;
    let mut bytes = [0u8; 16];
    rng.fill_bytes(&mut bytes);

    let name = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();

    dst.with_file_name(format!(".{name}.tmp"))
}
