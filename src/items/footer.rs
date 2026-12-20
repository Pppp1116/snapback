use std::ffi::OsStr;
use std::fmt::Display;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, ErrorKind, Read, Seek, Write};
use std::path::{Path, PathBuf};

#[cfg(test)]
use bolero::TypeGenerator;
#[cfg(test)]
use bolero::generator::*;
use encode_macro::Encode;

use crate::io::atomic_writer::{AtommicWriter, Finalize};
use crate::io::hash_writer::HashWriter;
use crate::io::readers::BufferIterator;
use crate::small_helpers::config::{MAX_COMPRESSION_LEVEL, MIN_COMPRESSION_LEVEL};
use crate::small_helpers::decoding::Encode;
use crate::small_helpers::error::{Result, SnapError};
use crate::small_helpers::time::Time;
use crate::small_helpers::tmp::unique_path;

#[cfg(test)]
#[macro_export]
macro_rules! inject_io {
    ($expr:expr) => {
        faine::inject_override_io_error!($expr)
    };
}
#[macro_export]
#[cfg(not(test))]
macro_rules! inject_io {
    ($expr:expr) => {
        $expr
    };
}

#[macro_export]
#[cfg(test)]
macro_rules! inject {
    ($expr:expr, $value:expr) => {
        faine::inject_override!($expr, $value)
    };
}
#[macro_export]
#[cfg(not(test))]
macro_rules! inject {
    ($expr:expr, $value:expr) => {
        $expr
    };
}
//Metadata related to an File
#[derive(Debug, Encode, PartialEq, Eq, Clone)]
#[cfg_attr(test, derive(TypeGenerator))]
pub(crate) struct ItemMetadata {
    #[cfg_attr(test, generator(produce::<String>().map_gen(PathBuf::from)))]
    path: PathBuf,
    time: Time,
}

impl Display for ItemMetadata {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Original File Path: {}\nBackup Date: {}",
            self.path.display(),
            self.time
        )
    }
}

impl ItemMetadata {
    pub(crate) fn new(path: impl Into<PathBuf>) -> Result<Self> {
        let time = Time::new()?;
        let path = path.into();

        if path.is_empty() {
            return Err(SnapError::EmptyPath);
        }

        Ok(Self {
            path,
            time,
        })
    }
    pub(crate) fn update_time(&mut self) -> Result<()> {
        let time = Time::new()?;
        self.time = time;
        Ok(())
    }

    const DIR_METADATA_NAME: &'static str = ".snapback_hidden_dir_metadata";
    //automatically appends their metadata name identifier if needed.
    //This is due to possible backwards compatibility, although I think it could just append because every caller...
    //Actually I don't remember a color that, hands it out, but let's skip this for now.
    pub(crate) fn save(&self, dst: impl AsRef<Path>) -> Result<()> {
        let dst = dst.as_ref();

        let dst = if dst.file_name() == Some(OsStr::new(Self::DIR_METADATA_NAME)) {
            dst.to_path_buf()
        } else {
            dst.join(Self::DIR_METADATA_NAME)
        };
        let mut file = AtommicWriter::new(dst)?;
        self.encode(&mut file)?;
        file.finalize()
    }
    pub(crate) fn read(path: impl AsRef<Path>) -> Result<Self> {
        let mut file = File::open(path.as_ref())?;

        let metadata = ItemMetadata::decode(&mut file)?;

        Ok(metadata)
    }
    pub(crate) fn append_metadata_if_needed(path: impl Into<PathBuf>) -> PathBuf {
        let path = path.into();
        
        if !path.ends_with(Self::DIR_METADATA_NAME) {
            path.join(Self::DIR_METADATA_NAME)
        } else {
            path
        }
    }
}

//A [Hash] in bytes
pub(crate) type HashBytes = [u8; 32];

#[derive(Encode, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(TypeGenerator, Clone))]
pub(crate) struct Unhashed(
    //the path where compressed will be written
    #[cfg_attr(test, generator(produce::<String>().map_gen(PathBuf::from)))] PathBuf,
);

#[derive(Encode, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(TypeGenerator, Clone))]
pub(crate) struct Hashed {
    zip_hash: HashBytes,
    contents_hash: HashBytes,
}

#[derive(Encode, Debug, PartialEq, Eq, Clone)]
#[cfg_attr(test, derive(TypeGenerator))]
pub(crate) struct Footer<State = Unhashed> {
    hash: State,
    metadata: ItemMetadata,
    times: u32,
}

impl<T> Footer<T> {
    pub(crate) fn metadata(&self) -> &ItemMetadata {
        &self.metadata
    }
}
impl Footer<Unhashed> {
    pub(crate) fn new(path: impl Into<PathBuf>, dst: impl Into<PathBuf>) -> Result<Self> {
        let metadata = ItemMetadata::new(path)?;
        let dst = unique_path(dst.into())?;

        Ok(Self {
            hash: Unhashed(dst),
            times: 0.try_into()?,
            metadata,
        })
    }

    ///inner private method used for tests
    fn create_inner<R: Read + Seek, W: Write + Seek + Finalize>(
        &self,
        reader: &mut R,
        mut dst: W,
        level: i32,
    ) -> Result<Footer<Hashed>> {
        let mut contents_hasher = blake3::Hasher::new();

        let mut hash_writer = HashWriter::new(&mut dst);
        let mut iter = BufferIterator::<_>::new(reader)?;

        let level = level.clamp(MIN_COMPRESSION_LEVEL, MAX_COMPRESSION_LEVEL);
        let mut encoder = zstd::stream::write::Encoder::new(&mut hash_writer, level)?;
        //hash both the zipped contents plus the normal ones
        //append to a file using th atomic writer
        while let Some(item) = iter.next()? {
            contents_hasher.update(item);
            inject_io!(encoder.write_all(item))?;
        }

        encoder.finish()?;
        contents_hasher.finalize();

        let zip_hash = hash_writer.finalize()?;
        let contents_hash = contents_hasher.finalize();

        let hashes = Hashed {
            zip_hash: *zip_hash.as_bytes(),
            contents_hash: *contents_hash.as_bytes(),
        };

        let header = Footer::<Hashed> {
            hash: hashes,
            metadata: self.metadata.clone(),
            times: self.times,
        };

        //save the offset
        let offset_before_header = dst.stream_position()?;
        //save header
        header.encode(&mut dst)?;

        //create a hash writer to write the offset
        let mut writer = HashWriter::new(&mut dst);
        writer.commit(&offset_before_header.to_le_bytes())?;

        // write the hash of offset to protect against forging
        let hash = writer.finalize()?;
        dst.write_all(hash.as_bytes())?;

        //close the file
        dst.finalize()?;

        Ok(header)
    }

    ///saves the file in location
    pub(crate) fn create(&self,level: i32) -> Result<Footer<Hashed>> {
        let mut reader = File::open(&self.metadata.path)?;
        let dst = AtommicWriter::new(&self.hash.0)?;
        self.create_inner(&mut reader, dst,level)
    }
}

impl Footer<Hashed> {
    fn get_offset<R: Read + Seek>(reader: &mut R) -> Result<u64> {
        const BEFORE_OFFSET: i64 = -(size_of::<u64>() as i64 + blake3::OUT_LEN as i64);
        //go before the offset

        reader.seek(std::io::SeekFrom::End(BEFORE_OFFSET))?;
        let mut offset = [0u8; size_of::<u64>()];
        let mut hash = [0u8; 32];

        reader.read_exact(&mut offset)?;
        reader.read_exact(&mut hash)?;

        let owned_my_hash = blake3::hash(&offset);
        let my_hash = owned_my_hash.as_slice();

        if my_hash != hash {
            return Err(SnapError::CorruptedFile("possible forged offset".into()));
        }

        let offset = u64::from_le_bytes(offset);
        reader.seek(std::io::SeekFrom::Start(offset))?;

        Ok(offset)
    }
    pub(crate) fn read_footer<R: Seek + Read>(reader: &mut R) -> Result<(Footer<Hashed>, u64)> {
        let offset = Footer::get_offset(reader)?;
        let footer = Footer::<Hashed>::decode(reader)?;
        inject_io!(reader.rewind())?;
        Ok((footer, offset))
    }

    fn restore_inner<R: Seek + Read, W: Write>(
        &self,
        offset: u64,
        reader: &mut R,
        contents_dst: &mut W,
    ) -> Result<()> {
        let mut limited = reader.take(offset);
        let mut iter = BufferIterator::<_>::new(&mut limited)?;

        let mut comp_hash = blake3::Hasher::new();

        let dst_buf_writter = BufWriter::new(contents_dst);
        let mut decoder = zstd::stream::write::Decoder::new(dst_buf_writter)?;

        while let Some(data) = iter.next()? {
            comp_hash.update(data);
            inject_io!(decoder.write_all(data))?;
        }

        inject_io!(decoder.flush())?;

        let comp_hash = comp_hash.finalize();

        if *comp_hash.as_bytes() != self.hash.zip_hash {
            return Err(SnapError::CorruptedFile(
                "file zipped contents potentially currupted".into(),
            ));
        }

        Ok(())
    }
    pub(crate) fn restore<R: Read + Seek>(reader: &mut R) -> Result<Footer<Hashed>> {
        let (footer, offset) = Footer::read_footer(reader)?;

        if let Some(parent) = footer.metadata.path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut file = match OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&footer.metadata.path)
        {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                return Err(SnapError::DestinationAlreadyExists(footer.metadata.path));
            }
            Err(e) => return Err(e.into()),
        };

        footer.restore_inner(offset, reader, &mut file)?;

        Ok(footer)
    }

    pub(crate) fn hash(&self) -> blake3::Hash {
        blake3::Hash::from_bytes(self.hash.contents_hash)
    }
    fn get_hash<R: Read + Seek>(r: &mut R) -> Result<HashBytes> {
        let (footer, _) = Footer::read_footer(r)?;
        Ok(footer.hash.contents_hash)
    }
}
#[cfg(test)]
mod tests {
    use std::fs::{File, OpenOptions};
    use std::io::{Cursor, Write};

    use bolero::generator::produce;
    use tempfile::tempdir;

    use crate::io::atomic_writer::AtommicWriter;
    use crate::items::footer::{Footer, Hashed, Unhashed};
    use crate::small_helpers::decoding::Encode;

    #[test]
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

        let mut file = File::open(footer.metadata.path.clone()).unwrap();
        let writer = AtommicWriter::new(&dst).unwrap();
        let footer = footer.create_inner(&mut file, writer, 3).unwrap();

        let mut file = File::open(dst).unwrap();

        Footer::get_offset(&mut file).unwrap();

        let n_footer = Footer::<Hashed>::decode(&mut file).unwrap();

        assert_eq!(n_footer, footer)
    }
    #[test]
    fn round_trip() {
        bolero::check!()
            .with_generator((
                produce::<Footer<Unhashed>>(),
                produce::<Vec<u8>>(),
                -5i32..=10,
            ))
            .cloned()
            .for_each(|(footer, file_data, level)| {
                let mut source = Cursor::new(&file_data);
                let mut archive = Cursor::new(Vec::new());

                let footer = footer
                    .create_inner(&mut source, &mut archive, level)
                    .unwrap();

                let mut restored = Vec::new();

                let (footer_read_back, offset) = Footer::read_footer(&mut archive).unwrap();

                footer_read_back
                    .restore_inner(offset, &mut archive, &mut restored)
                    .unwrap();

                assert_eq!(footer, footer_read_back, "footer mismatched");
                assert_eq!(footer.hash(), blake3::hash(&file_data));
                assert_eq!(file_data, restored, "contents differ")
            });
    }
    #[test]
    fn decode_arbitrary_bytes() {
        bolero::check!()
            .with_type::<Vec<u8>>()
            .cloned()
            .for_each(|bytes| {
                let mut reader = Cursor::new(bytes);
                let _ = Footer::read_footer(&mut reader);
            });
    }
}
