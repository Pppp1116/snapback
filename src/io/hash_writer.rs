use std::fs::{File, OpenOptions};
use std::hash::Hasher;
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use std::random::{Rng, SystemRng};

use blake3::Hash;

use crate::small_helpers::error::{Result, SnapError};

pub(crate) trait CryptHasher {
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
pub(crate) struct HashWriter<W: Write, H = blake3::Hasher> {
    dst: BufWriter<W>,
    hash: H,
}

impl<W: Write, H: CryptHasher> Write for HashWriter<W, H> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.dst.write(buf)?;
        self.hash.update(&buf[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.dst.flush()
    }
}

impl<W: Write, H: CryptHasher> HashWriter<W, H> {
    pub(crate) fn with_hasher(dst: W, hash: H) -> HashWriter<W, H> {
        Self {
            dst: BufWriter::new(dst),
            hash,
        }
    }
    pub(crate) fn commit(&mut self, data: &impl AsRef<[u8]>) -> Result<()> {
        self.write_all(&data.as_ref())?;
        Ok(())
    }
    //return the hash and flush the buffer
    pub(crate) fn finalize(mut self) -> Result<H::Output> {
        self.dst.flush()?;
        let hash = self.hash.finalize();
        Ok(hash)
    }
}
impl<W: Write> HashWriter<W, blake3::Hasher> {
    pub(crate) fn new(dst: W) -> Self {
        Self {
            dst: BufWriter::new(dst),
            hash: blake3::Hasher::new(),
        }
    }
}

#[cfg(test)]
mod test {
    use std::hash::Hash;
    use std::io::{Cursor, Write};

    use crate::io::hash_writer::HashWriter;

    fn check_if_hashes_correct() {
        let mut vec = Vec::new();
        let mut hasher = HashWriter::new(&mut vec);
        let person = Vec::from(b"You know, Pearson, I was just telling Lenny about the time we were stuck outside Cheyenne during that blizzard in '84. We didn't have a scrap of meat left, just two tins of lard and a bag of coffee beans that had gone mostly green.");

        hasher.write_all(&person).unwrap();

        let sec = Vec::from(b"(scoffs, wiping his hands on his apron) Please, Mr. Matthews. A man of my culinary background doesn't need to hear horror stories about lard. Back in the Navy, I once fed forty men for three weeks on nothing but hardtack, pickled cabbage, and whatever gulls were foolish enough to land on the rigging.");

        hasher.write_all(&sec).unwrap();

        let hash = hasher.finalize().unwrap();

        let mut cmp_hash = blake3::Hasher::new();
        cmp_hash.update(&person);
        cmp_hash.update(&sec);

        let cmp_hash = cmp_hash.finalize();

        assert_eq!(cmp_hash, hash);
        let mut total = Vec::new();
        total.push(person);
        total.push(sec);

        let total = total.into_iter().flatten().collect::<Vec<u8>>();

        assert_eq!(total, vec);
    }
    #[test]
    fn test_write_hash_update() {
        bolero::check!()
            .with_type::<Vec<u8>>()
            .cloned()
            .for_each(|contents| {
                let mut vec = Cursor::new(Vec::new());

                let mut writer = HashWriter::new(vec);

                writer.write(&contents).unwrap();

                let hash = blake3::hash(&contents);

                let finale = writer.finalize().unwrap();
                assert_eq!(hash, finale)
            })
    }
}
