use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

use blake3::{Hash, Hasher};

use crate::io::readers::BufferIterator;
use crate::small_helpers::error::Result;

pub(crate) struct HashReader<R: Read> {
    src: R,
}

impl<R: Read + Seek> HashReader<R> {
    fn new_inner(src: R) -> Self {
        Self { src }
    }

    pub(crate) fn read_all(&mut self)-> Result<Hash>{
        let mut iter = BufferIterator::<_>::new(&mut self.src)?;
        let mut hasher = blake3::Hasher::new();
        
        while let Some(data) = iter.next()? {
            hasher.update(&data);
        }

        let hash = hasher.finalize();

        Ok(hash)
    }
}
impl HashReader<File> {
    pub(crate) fn new_from_path(path: impl AsRef<Path>) -> Result<Self> {
        let  file = File::open(path)?;
        Ok(Self { src: file })
    }
}

