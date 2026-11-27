use crate::small_helpers::error::{Result, SnapEror};
use crate::small_helpers::tmp::tmp_path;
use blake3::Hash;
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
#[must_use = "its important to get errors so the writes are safe"]
pub struct AtommicWriter {
    dst: PathBuf,
    tmp_path: PathBuf,
    tmp: BufWriter<File>,
}

impl AtommicWriter {
    pub fn new(dst: PathBuf) -> Result<Self> {
        let path = tmp_path(&dst);
        let tmp_file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)?;

        Ok(Self {
            dst,
            tmp_path: path,
            tmp: BufWriter::new(tmp_file),
        })
    }
    pub fn commit(&mut self, data: &[u8]) -> Result<u64> {
        self.tmp.write_all(data)?;
        let pos = self.tmp.stream_position()?;
        Ok(pos)
    }

    pub fn current_offset(&mut self) -> Result<u64> {
        self.tmp.stream_position().map_err(Into::into)
    }
    pub fn finalize(mut self) -> Result<()> {
        self.tmp.flush()?;
        self.tmp.get_ref().sync_all()?;

        std::fs::rename(&self.tmp_path, &self.dst)?;

        File::open(self.dst.parent().ok_or(SnapEror::EncodeError)?)?.sync_all()?;

        Ok(())
    }
}

impl Write for AtommicWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.tmp.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.tmp.flush()
    }
}
