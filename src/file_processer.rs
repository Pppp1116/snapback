use crate::snapshot::{Result, SnapEror};
use std::collections::binary_heap::Iter;
use std::convert::AsRef;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;

pub struct BufferIterator<F: Read, const BUFFER_SIZE: usize = { 1024 * 1024 }> {
    reader: F,
    buffer: Box<[u8]>,
}

impl<const N: usize, R: Read> BufferIterator<R, N> {
    pub fn new(reader: R) -> Result<Self> {
        const { assert!(N != 0) }

        let buffer = Box::new([0u8; N]);

        Ok(Self {
            reader,
            buffer,
        })
    }

    pub fn next(&mut self) -> Result<Option<&[u8]>> {
        let n = self.reader.read(&mut self.buffer)?;

        if n == 0 {
            return Ok(None);
        }

        Ok(Some(&self.buffer[..n]))
    }
}

pub trait IntoReader {
    type Reader;

    fn into_reader(self) -> Result<Self::Reader>;
}

pub struct FromFile<P>(pub P);

impl<T: AsRef<Path>> IntoReader for FromFile<T> {
    type Reader = File;

    fn into_reader(self) -> Result<Self::Reader> {
        let path = self.0.as_ref();

        let file = File::open(path)?;

        Ok(file)
    }
}
