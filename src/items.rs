use crate::decoding::Encode;
use crate::error::{Result, SnapEror};
use crate::file_processer::BufferIterator;
use crate::file_processer::FromFile;
use crate::file_processer::IntoReader;
use crate::io::SafeWriter;
use crate::time::Time;
use blake3::Hash;
use encode_macro::Encode;
use std::fs::File;
use std::path::{Path, PathBuf};

#[derive(Debug, Encode, PartialEq, Eq)]
struct ItemMetadata {
    path: PathBuf,
    time: Time,
}

impl ItemMetadata {
    pub fn new(path: impl Into<PathBuf>) -> Result<Self> {
        let time = Time::new()?;

        Ok(Self {
            path: path.into(),
            time,
        })
    }
}

type HashBytes = [u8; 32];

#[derive(Encode)]
struct Unhashed(PathBuf);
#[derive(Encode, Debug)]
struct Hashed {
    zip_hash: HashBytes,
    contents_hash: HashBytes,
}
#[derive(Encode, Debug)]
struct Footer<State = Unhashed> {
    uncompressed_hash: State,
    metadata: ItemMetadata,
    times: u32,
}

impl Footer<Unhashed> {
    fn new(path: impl Into<PathBuf>, dst: PathBuf) -> Result<Self> {
        let metadata = ItemMetadata::new(path)?;

        Ok(Self {
            uncompressed_hash: Unhashed(dst),
            times: 0.try_into()?,
            metadata,
        })
    }

    ///holds the contents on a tmp file
    #[must_use = "dont forget to run writer.finalize"]
    fn create(self, dst: PathBuf) -> Result<()> {
        let mut zip_hasher = blake3::Hasher::new();
        let mut contents_hasher = blake3::Hasher::new();
        let reader = FromFile(&self.metadata.path).into_reader()?;

        let mut file = SafeWriter::new(dst)?;
        let mut iter = BufferIterator::<File>::new(reader)?;

        while let Some(item) = iter.mnext()? {
            let encoded = zstd::encode_all(item, 20).map_err(|_| SnapEror::EncodeError)?;

            //hash the encoded and raw
            contents_hasher.update(item);
            zip_hasher.update(&encoded);

            file.commit(&encoded)?;
        }

        let zip = zip_hasher.finalize();
        let contents = contents_hasher.finalize();

        let hashes = Hashed {
            zip_hash: *zip.as_bytes(),
            contents_hash: *contents.as_bytes(),
        };

        let header = Footer::<Hashed> {
            uncompressed_hash: hashes,
            metadata: self.metadata,
            times: self.times,
        };

        //save header
        header.encode(&mut file);
        //close the file
        file.finalize()?;

        Ok(())
    }
}

mod tests {
    use std::path::Path;

    use zstd::zstd_safe::WriteBuf;

    use crate::{items::ItemMetadata, time::Time};

    #[test]
    fn derive_macro() {
        let path = Path::new("banana/vanana");
        let meta = ItemMetadata {
            path: path.to_path_buf(),
            time: Time::new().unwrap(),
        };
        let mut vec = Vec::new();
        let bytes = meta.encode(&mut vec).unwrap();

        let from_b = ItemMetadata::decode(&mut vec.as_slice()).unwrap();
        assert_eq!(meta, from_b)
    }
}
