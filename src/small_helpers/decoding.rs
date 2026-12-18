use std::collections::HashMap;
use std::convert::AsRef;
use std::ffi::{OsStr, OsString};
use std::hash::Hash;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

use blake3::{Hash, OUT_LEN};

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
impl<K: Encode + Eq + Hash, V: Encode> Encode for HashMap<K, V> {
    const ENCODE_SIZE: Option<usize> = None;

    fn encode<W: std::io::Write>(&self, writter: &mut W) -> Result<()> {
        let len = self.len() as u64;

        writter.write_all(&len.to_le_bytes())?;
        for (k, v) in self {
            k.encode(writter)?;
            v.encode(writter)?;
        }

        Ok(())
    }
    fn decode<R: std::io::Read>(reader: &mut R) -> Result<Self>
    where
        Self: Sized,
    {
        let mut buf = [0u8; size_of::<u64>()];
        reader.read_exact(&mut buf)?;

        let num = u64::from_le_bytes(buf);

        let mut hasmap = HashMap::new();

        if num > MAX_TEST_SIZE {
            return Err(SnapEror::InvalidTextLen(num));
        }

        for _ in 0..num {
            let key = K::decode(reader)?;
            let value = V::decode(reader)?;
            hasmap.insert(key, value);
        }
        Ok(hasmap)
    }
}
impl Encode for blake3::Hash {
    const ENCODE_SIZE: Option<usize> = Some(blake3::OUT_LEN);

    fn encode<W: std::io::Write>(&self, writter: &mut W) -> Result<()> {
        writter.write_all(self.as_bytes())?;
        Ok(())
    }

    fn decode<R: std::io::Read>(reader: &mut R) -> Result<Self>
    where
        Self: Sized,
    {
        let mut buf = [0u8; OUT_LEN];
        reader.read_exact(&mut buf)?;

        Ok(blake3::Hash::from_bytes(buf))
    }
}
