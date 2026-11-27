use std::fs::{File, OpenOptions};
use std::hash::Hasher;
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use std::random::{Rng, SystemRng};

use blake3::Hash;

use crate::small_helpers::error::{Result, SnapEror};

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

///[`HashWriter`] is a writer that hashes everyting it writes
/// when finalize is called it returns the hash
pub struct HashWriter<W: Write, H = blake3::Hasher> {
    dst: BufWriter<W>,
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
        Self {
            dst: BufWriter::new(dst),
            hash,
        }
    }
    pub fn commit(&mut self, data: &impl AsRef<[u8]>) -> Result<()> {
        self.write_all(&data.as_ref())?;
        self.hash.update(data);

        Ok(())
    }
    //return the hash and flush the buffer
    pub fn finalize(mut self) -> Result<H::Output> {
        self.dst.flush()?;
        let hash = self.hash.finalize();
        Ok(hash)
    }
}
impl<W: Write> HashWriter<W, blake3::Hasher> {
    pub fn new(dst: W) -> Self {
        Self {
            dst: BufWriter::new(dst),
            hash: blake3::Hasher::new(),
        }
    }
}
