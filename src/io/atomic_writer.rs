use std::fs::{self, File};
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};

use crate::items::small_helpers::error::{Result, SnapError};
use crate::items::small_helpers::tmp::tmp_path_with_dst;

#[must_use = "its important to get errors so the writes are safe"]
///the file is not required to exist
///
pub(crate) struct AtommicWriter {
    dst: PathBuf,
    tmp_path: PathBuf,
    tmp: BufWriter<File>,
    committed: bool,
}

impl AtommicWriter {
    pub(crate) fn new_overwrite(dst: impl Into<PathBuf>) -> Result<Self> {
        let dst = dst.into();
        let (path, tmp_file) = tmp_path_with_dst(&dst)?;

        Ok(Self {
            dst,
            tmp_path: path,
            tmp: BufWriter::new(tmp_file),
            committed: false,
        })
    }
    pub(crate) fn new(dst: impl Into<PathBuf>) -> Result<Self> {
        let dst = dst.into();

        if dst.exists() {
            println!("Aborting:");
            println!("Theres already a item at {}.", dst.display());

            return Err(SnapError::DestinationAlreadyExists(dst.into()));
        }

        Self::new_overwrite(dst)
    }
    pub(crate) fn commit(&mut self, data: &[u8]) -> Result<u64> {
        self.tmp.write_all(data)?;
        let pos = self.tmp.stream_position()?;
        Ok(pos)
    }

    pub(crate) fn current_offset(&mut self) -> Result<u64> {
        self.tmp.stream_position().map_err(Into::into)
    }
}

impl Finalize for AtommicWriter {
    fn finalize(mut self) -> Result<()> {
        self.tmp.flush()?;
        self.tmp.get_ref().sync_all()?;

        fs::rename(&self.tmp_path, &self.dst)?;
        self.committed = true;

        File::open(self.dst.parent().ok_or(SnapError::EncodeError)?)?.sync_all()?;

        Ok(())
    }
}

impl Drop for AtommicWriter {
    fn drop(&mut self) {
        if !self.committed {
            let _ = fs::remove_file(&self.tmp_path);
        }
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
impl Seek for AtommicWriter {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        self.tmp.seek(pos)
    }
}

pub(crate) trait Finalize {
    fn finalize(self) -> Result<()>;
}

/// some traits for tests
#[cfg(test)]
impl Finalize for &mut std::io::Cursor<Vec<u8>> {
    fn finalize(self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write};

    use crate::io::atomic_writer::{AtommicWriter, Finalize};

    #[test]
    fn normal_write() {
        let data = String::from(
            "I had a son… he passed away. I had a girl who loved me… I threw that away. My momma died when I was a kid, and my daddy… well, I watched him die. And it weren’t soon enough.",
        );
        let dir = tempfile::tempdir().unwrap();
        let dst = dir.path().join("dst");

        let mut writer = AtommicWriter::new(dst.clone()).unwrap();
        writer.write_all(&data.as_bytes()).unwrap();

        writer.finalize().unwrap();

        let mut file = File::open(dst).unwrap();

        let mut string = String::with_capacity(data.capacity());
        file.read_to_string(&mut string).unwrap();

        assert_eq!(string, data);
    }
    #[test]
    fn abandoned_write_unchanged() {
        let data = String::from(
            "My husband died a long time ago. Life is full of pain. But there is also love, and beauty.",
        );
        let dir = tempfile::tempdir().unwrap();
        let dst = dir.path().join("dst");
        {
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&dst)
                .unwrap();
            file.write_all(&data.as_bytes()).unwrap();
            drop(file);
        }
        {
            //do not flush it
            let mut writer = AtommicWriter::new_overwrite(dst.clone()).unwrap();
            writer.write_all(&data.as_bytes()).unwrap();
        }

        let mut file = File::open(&dst).unwrap();
        let mut string = String::with_capacity(data.capacity());
        file.read_to_string(&mut string).unwrap();

        assert_eq!(data, string);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
