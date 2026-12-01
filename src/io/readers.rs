use std::convert::AsRef;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

use crate::small_helpers::error::Result;

pub(crate) struct BufferIterator<F: Read + Seek, const BUFFER_SIZE: usize = { 1024 * 1024 }> {
    reader: F,
    buffer: Box<[u8]>,
}

impl<const N: usize, R: Read + Seek> BufferIterator<R, N> {
    pub(crate) fn new(reader: R) -> Result<Self> {
        const { assert!(N != 0) }

        let buffer = vec![0u8; N].into_boxed_slice();

        Ok(Self { reader, buffer })
    }

    pub(crate) fn next(&mut self) -> Result<Option<&[u8]>> {
        let n = self.reader.read(&mut self.buffer)?;

        if n == 0 {
            return Ok(None);
        }

        Ok(Some(&self.buffer[..n]))
    }
    pub(crate) fn reset(&mut self) -> Result<()> {
        self.reader.rewind()?;
        Ok(())
    }
}

pub(crate) trait IntoReader {
    type Reader;

    fn into_reader(self) -> Result<Self::Reader>;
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
    #[test]
    fn test_buffer_iter() {
        let banana = Banana::new(b"batatinha,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,jakdjljaljdf");

        let mut buf = BufferIterator::<Cursor<&[u8]>, 3>::new(Cursor::new(banana.batata)).unwrap();

        let mut bytes = Vec::new();

        while let Some(item) = buf.next().unwrap() {
            bytes.extend_from_slice(item);
        }

        assert_eq!(banana.batata, bytes)
    }
    #[test]
    fn test_buffer_iter_round() {
        bolero::check!().with_type::<Vec<u8>>().for_each(|data| {
            let mut iter = BufferIterator::<_, 3>::new(Cursor::new(data)).unwrap();

            let mut finale = Vec::new();
            while let Some(item) = iter.next().unwrap() {
                finale.extend_from_slice(item);
            }

            assert_eq!(&finale, data);
        });
    }
}
