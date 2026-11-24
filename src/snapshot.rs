use crate::file_processer::BufferIterator;
use crate::file_processer::FromFile;
use crate::file_processer::IntoReader;
use crate::time::Time;
use blake3::Hash;
use std::array::TryFromSliceError;
use std::borrow::Cow;
use std::ffi::OsStr;
use std::ffi::OsString;
use std::io::Write;
use std::num::TryFromIntError;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::path::PathBuf;
use std::time::{SystemTime, SystemTimeError};

#[derive(thiserror::Error, Debug)]
pub enum SnapEror {
    #[error("slice error: 0")]
    Conversion(#[from] TryFromSliceError),
    #[error("system time: 0")]
    SystemTime(#[from] SystemTimeError),
    #[error("try from int error: 0")]
    IntError(#[from] TryFromIntError),
    #[error("io error: 0")]
    Io(#[from] std::io::Error),

    #[error("operation aborted due to encoding error")]
    EncodeError,
}

pub type Result<T> = std::result::Result<T, SnapEror>;

pub trait Serialization: Sized {
    fn deserialize(source: &[u8]) -> Result<Self>;
    fn serialize(&self) -> Cow<'_, [u8]>;
}

#[derive(Debug)]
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

struct Unhashed;

#[derive(Debug)]
struct Footer<State = Unhashed> {
    hash_state: State,
    metadata: ItemMetadata,
    times: u32,
}

impl Footer<Unhashed> {
    fn new(path: impl Into<PathBuf>) -> Result<Self> {
        let metadata = ItemMetadata::new(path)?;

        Ok(Self {
            hash_state: Unhashed,
            times: 0.try_into()?,
            metadata,
        })
    }

    fn hash(mut self) -> Result<Footer<Hash>> {
        let mut hasher = blake3::Hasher::new();
        let reader = FromFile(self.metadata.path).into_reader()?;

        let iter = BufferIterator::new(reader)?;
        //TODO: gget the destination

        while let Some(item) = iter.next()? {
            hasher.update(item);
            //TODO: CONfigurable size
            let encoded = zstd::encode_all(item, 20).map_err(|_| SnapEror::EncodeError)?;
        }
        let new_hash = hasher.finalize();

        Ok()
    }
}

trait Encode {
    const ENCODE_SIZE: Option<usize>;

    fn encode<W: std::io::Write>(&self, writter: &mut W) -> Result<()>;
    fn decode<R: std::io::Read, D: AsRef<[u8]>>(reader: R, dst: &mut D) -> Result<()>;
}

fn encode_text<T: AsRef<OsStr> + Sized, W: Write>(text: T, writer: &mut W) -> Result<()> {
    let bytes = text.as_ref().as_bytes();
    let len = u16::try_from(bytes.len())?.to_le_bytes();
    writer.write_all(&len)?;
    writer.write_all(bytes);

    Ok(())
}

macro_rules! impl_text_encode {
    ($($ty:ty),*) => {
        $(
            impl Encode for $ty {
                const ENCODE_SIZE: Option<usize> = None;

                fn encode<W: Write>(
                    &self,
                    writer: &mut W,
                ) -> Result<()> {
                    encode_text(self, writer)?;
                        Ok(())
                }
            }
        )*
    };
}

impl_text_encode!(String, str, Path, PathBuf, OsStr, OsString);

macro_rules! impl_num_encode {
    ($($type:ty),* $(,)?) => {
        $(
            impl Encode for $type {
                const ENCODE_SIZE: Option<usize> =
                    Some(size_of::<$type>());

                fn encode<W: Write>(
                    &self,
                    writer: &mut W,
                ) -> Result<()> {
                    writer.write_all(&self.to_le_bytes())?;
                    Ok(())
                }
            }
        )*
    };
}

impl_num_encode!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, f32, f64,);
