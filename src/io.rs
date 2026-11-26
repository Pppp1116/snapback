use crate::{
    error::{Result, SnapEror},
    time::Time,
};
use std::fs::File;
use std::io::Write;
use std::{
    fs::OpenOptions,
    io::BufWriter,
    path::{Path, PathBuf},
    random::{Rng, SystemRng},
};

#[inline]
fn tmp_path() -> PathBuf {
    let mut rng = SystemRng;
    let mut bytes = [0u8; 16];
    rng.fill_bytes(&mut bytes);

    let name = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();

    let path = PathBuf::from(format!(".snapshot/tmp/.{name}")).with_extension("tmp");

    path
}

#[must_use = "its important to get errors so the writes are safe"]
pub struct SafeWriter {
    dst: PathBuf,
    tmp_path: PathBuf,
    tmp: BufWriter<File>,
}

impl SafeWriter {
    pub fn new(dst: PathBuf) -> Result<Self> {
        let path = tmp_path();
        let tmp_file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)?;

        Ok(Self {
            dst: dst,
            tmp_path: path,
            tmp: BufWriter::new(tmp_file),
        })
    }
    pub fn commit(&mut self, data: &[u8]) -> Result<()> {
        self.tmp.write_all(&data)?;
        Ok(())
    }

    pub fn finalize(mut self) -> Result<()> {
        self.tmp.flush()?;
        self.tmp.get_ref().sync_all()?;

        std::fs::rename(&self.tmp_path, &self.dst)?;

        File::open(self.dst.parent().ok_or(SnapEror::EncodeError)?)?.sync_all()?;

        Ok(())
    }
}

impl Write for SafeWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.tmp.write(&buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.tmp.flush()
    }
}
