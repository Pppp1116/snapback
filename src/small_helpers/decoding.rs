use std::collections::BTreeMap;
use std::convert::AsRef;
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

use crate::small_helpers::error::{Result, SnapEror};

pub(crate) trait Encode {
    const ENCODE_SIZE: Option<usize>;

    fn encode<W: std::io::Write>(&self, writter: &mut W) -> Result<()>;
    fn decode<R: std::io::Read>(reader: &mut R) -> Result<Self>
    where
        Self: Sized;
}
fn encode_text<T: AsRef<OsStr> + Sized, W: Write>(text: T, writer: &mut W) -> Result<()> {
    let bytes = text.as_ref().as_bytes();
    let len = u64::try_from(bytes.len())?.to_le_bytes();
    writer.write_all(&len)?;
    writer.write_all(bytes)?;

    Ok(())
}
const MAX_TEST_SIZE: u64 = 1024 * 1024;
fn decode_text<R: Read>(reader: &mut R) -> Result<Box<[u8]>> {
    let mut b = [0u8; size_of::<u64>()];
    reader.read_exact(&mut b)?;
    let len = u64::from_le_bytes(b);

    if len > MAX_TEST_SIZE {
        return Err(SnapEror::InvalidTextLen(len));
    }

    let mut contents = vec![0u8; len as usize];
    reader.read_exact(&mut contents)?;

    Ok(contents.into_boxed_slice())
}
macro_rules! impl_text_encode {
    ($($ty:ty => $convert:expr),* $(,)?) => {
        $(
            impl Encode for $ty {
                const ENCODE_SIZE: Option<usize> = None;

                fn encode<W: Write>(
                    &self,
                    writer: &mut W,
                ) -> Result<()> {
                    encode_text(self, writer)
                }

                fn decode<R: Read>(
                    reader: &mut R,
                ) -> Result<Self> {
                    ($convert)(decode_text(reader)?.into_vec())
                }
            }
        )*
    };
}
use std::os::unix::ffi::OsStringExt;

impl_text_encode!(
    String   => |buf| Ok(String::from_utf8(buf)?),
    OsString => |buf| Ok(OsString::from_vec(buf)),
    PathBuf  => |buf| Ok(PathBuf::from(OsString::from_vec(buf))),
);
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
                fn decode<R:std::io::Read>(reader:&mut R)->Result<Self>{
                   let mut buf = [0u8; size_of::<Self>()];

                    reader.read_exact(&mut buf)?;
                    let item = Self::from_le_bytes(buf);
                    Ok(item)
                }
            }
        )*
    };
}

impl_num_encode!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, f32, f64,);

impl<const T: usize> Encode for [u8; T] {
    const ENCODE_SIZE: Option<usize> = Some(T);

    fn encode<W: std::io::Write>(&self, writter: &mut W) -> Result<()> {
        writter.write_all(self)?;

        Ok(())
    }
    fn decode<R: std::io::Read>(reader: &mut R) -> Result<Self>
    where
        Self: Sized,
    {
        let mut buf = [0u8; T];
        reader.read_exact(&mut buf)?;

        Ok(buf)
    }
}

impl<K: Encode + Ord, V: Encode> Encode for BTreeMap<K, V> {
    const ENCODE_SIZE: Option<usize> = None;

    fn encode<W: Write>(&self, writer: &mut W) -> Result<()> {
        u64::try_from(self.len())?.encode(writer)?;
        for (key, value) in self {
            key.encode(writer)?;
            value.encode(writer)?;
        }
        Ok(())
    }

    fn decode<R: Read>(reader: &mut R) -> Result<Self> {
        let count = u64::decode(reader)?;
        let mut entries = Self::new();
        for _ in 0..count {
            let key = K::decode(reader)?;
            let value = V::decode(reader)?;
            entries.insert(key, value);
        }
        Ok(entries)
    }
}

impl Encode for blake3::Hash {
    const ENCODE_SIZE: Option<usize> = Some(blake3::OUT_LEN);

    fn encode<W: Write>(&self, writer: &mut W) -> Result<()> {
        self.as_bytes().encode(writer)
    }

    fn decode<R: Read>(reader: &mut R) -> Result<Self> {
        Ok(Self::from_bytes(<[u8; blake3::OUT_LEN]>::decode(reader)?))
    }
}
