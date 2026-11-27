use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

use encode_macro::Encode;

use crate::io::atomic_writer::AtommicWriter;
use crate::io::hash_writer::HashWriter;
use crate::io::readers::{BufferIterator, FromFile, IntoReader};
use crate::small_helpers::decoding::Encode;
use crate::small_helpers::error::{Result, SnapEror};
use crate::small_helpers::time::Time;

//Metadata related to an File
#[derive(Debug, Encode, PartialEq, Eq, Clone)]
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

//A [Hash] in bytes
type HashBytes = [u8; 32];

#[derive(Encode, Debug, PartialEq, Eq)]
struct Unhashed(PathBuf);
#[derive(Encode, Debug, PartialEq, Eq)]
struct Hashed {
    zip_hash: HashBytes,
    contents_hash: HashBytes,
}

#[derive(Encode, Debug, PartialEq, Eq, Clone)]
struct Footer<State = Unhashed> {
    uncompressed_hash: State,
    metadata: ItemMetadata,
    times: u32,
}

impl Footer<Unhashed> {
    pub fn new(path: impl Into<PathBuf>, dst: PathBuf) -> Result<Self> {
        let metadata = ItemMetadata::new(path)?;

        Ok(Self {
            uncompressed_hash: Unhashed(dst),
            times: 0.try_into()?,
            metadata,
        })
    }

    ///inner private method used for tests
    fn create_inner(self) -> Result<Footer<Hashed>> {
        let mut zip_hasher = blake3::Hasher::new();
        let mut contents_hasher = blake3::Hasher::new();
        let reader = FromFile(&self.metadata.path).into_reader()?;

        let mut file = AtommicWriter::new(self.uncompressed_hash.0)?;
        let mut iter = BufferIterator::<File>::new(reader)?;

        //hash both the zipped contents plus the normal ones
        //append to a file using th atomic writer
        while let Some(item) = iter.next()? {
            let encoded = zstd::encode_all(item, 20).map_err(|_| SnapEror::EncodeError)?;

            //hash the encoded and raw
            contents_hasher.update(item);
            zip_hasher.update(&encoded);
        }

        //save both hashes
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

        //save the offset
        let offset_before_header = file.current_offset()?;
        //save header
        header.encode(&mut file)?;

        //create a hash writer to write the offset
        let mut writer = HashWriter::new(&mut file);
        writer.commit(&offset_before_header.to_le_bytes())?;

        // write the hash of offset to protect against forging
        let hash = writer.finalize()?;
        file.write_all(hash.as_bytes())?;

        //close the file
        file.finalize()?;

        Ok(header)
    }

    ///holds the contents on a tmp file
    #[must_use = "dont forget to run writer.finalize"]
    pub fn create(self) -> Result<()> {
        let _ = self.create_inner();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File, OpenOptions};
    use std::io::{Seek, Write};
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    use tempfile::{tempdir, tempfile};

    use crate::footer::{Footer, Hashed, ItemMetadata};
    use crate::small_helpers::decoding::Encode;
    use crate::small_helpers::time::Time;

    #[test]
    fn derive_macro() {
        let path = Path::new("banana/vanana");
        let meta = ItemMetadata {
            path: path.to_path_buf(),
            time: Time::new().unwrap(),
        };
        let mut vec = Vec::new();
        meta.encode(&mut vec).unwrap();

        let from_b = ItemMetadata::decode(&mut vec.as_slice()).unwrap();
        assert_eq!(meta, from_b)
    }

    #[test]
    #[ignore = "not finished"]
    #[cfg(any())]
    fn create() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("src");
        let dst = dir.path().join("result");

        let data = b"jonh likes potatos i trow potatos to jonh";
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .open(&src)
            .unwrap();

        file.write_all(data).unwrap();

        let footer = Footer::new(src, dst.clone()).unwrap();

        let footer = footer.create_inner().unwrap();

        let mut file = File::open(dst).unwrap();
        file.seek(std::io::SeekFrom::End(-(footer_size as i64)))
            .unwrap();
        let rfooter = Footer::<Hashed>::decode(&mut file).unwrap();

        assert_eq!(footer, rfooter)
    }
}
