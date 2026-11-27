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

pub trait CryptHasher {
    type Output;

    fn update(&mut self, data: impl AsRef<[u8]>);
    fn new() -> Self;
    fn finalize(self) -> Self::Output;
}

impl CryptHasher for blake3::Hasher {
    type Output = Hash;

    fn update(&mut self, data: impl AsRef<[u8]>) {
        blake3::Hasher::update(self, data.as_ref());
    }
    fn new() -> Self {
        blake3::Hasher::new()
    }
    fn finalize(self) -> Self::Output {
        blake3::Hasher::finalize(&self)
    }
}
pub struct HashWriter<W: Write, H = blake3::Hasher> {
    dst: W,
    hash: H,
}

impl<W: Write, H> Write for HashWriter<W, H> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.dst.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.dst.flush()
    }
}

impl<W: Write, H: CryptHasher> HashWriter<W, H> {
    pub fn with_hasher(dst: W, hash: H) -> HashWriter<W, H> {
        Self { dst, hash }
    }
    pub fn commit(&mut self, data: &impl AsRef<[u8]>) -> Result<()> {
        self.write_all(&data.as_ref())?;
        self.hash.update(data);

        Ok(())
    }
    pub fn finalize(self) -> H::Output {
        self.hash.finalize()
    }
}
impl<W: Write> HashWriter<W, blake3::Hasher> {
    pub fn new(dst: W) -> Self {
        Self {
            dst,
            hash: blake3::Hasher::new(),
        }
    }
}
