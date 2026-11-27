use crate::small_helpers::error::Result;
use std::convert::AsRef;
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub struct BufferIterator<F: Read, const BUFFER_SIZE: usize = { 1024 * 1024 }> {
    reader: F,
    buffer: Box<[u8]>,
}

impl<const N: usize, R: Read> BufferIterator<R, N> {
    pub fn new(reader: R) -> Result<Self> {
        const { assert!(N != 0) }

        let buffer = Box::new([0u8; N]);

        Ok(Self { reader, buffer })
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

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use crate::io::readers::BufferIterator;

    struct Banana<'a> {
        batata: &'a [u8],
    }
    impl<'a> Banana<'a> {
        fn new(batata: &'a [u8]) -> Self {
            Self { batata }
        }
    }
    fn test() {
        let banana = Banana::new(b"batatinha,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,jakdjljaljdf");

        let mut buf = BufferIterator::<Cursor<&[u8]>, 3>::new(Cursor::new(banana.batata)).unwrap();

        let mut bytes = Vec::new();

        while let Some(item) = buf.next().unwrap() {
            bytes.extend_from_slice(item);
        }

        assert_eq!(banana.batata, bytes)
    }
}
