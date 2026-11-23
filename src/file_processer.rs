use crate::snapshot::{Result, SnapEror};
use std::collections::binary_heap::Iter;
use std::convert::AsRef;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;

pub struct FileIterator<const BUFFER_SIZE: usize> {
    file: File,
    buffer: Box<[u8]>,
}

impl<const N: usize> FileIterator<N> {
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        let file = File::open(path)?;
        let buffer = Box::new([0u8; N]);
        Ok(Self { file, buffer })
    }

    pub fn next(&mut self) -> Result<Option<&[u8]>> {
        let n = self.file.read(&mut self.buffer)?;

        if n == 0 {
            return Ok(None);
        }

        Ok(Some(&self.buffer[..n]))
    }
}
