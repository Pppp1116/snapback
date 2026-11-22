use blake3::Hash;
use std::array::TryFromSliceError;
use std::borrow::Cow;
use std::path::PathBuf;
use std::time::{SystemTime, SystemTimeError};

#[derive(thiserror::Error, Debug)]
pub enum SnapEror {
    #[error("slice error: 0")]
    Conversion(#[from] TryFromSliceError),
    #[error("system time: 0")]
    SystemTime(#[from] SystemTimeError),
}

pub type Result<T> = std::result::Result<T, SnapEror>;

pub trait Serialization: Sized {
    fn deserialize(source: &[u8]) -> Result<Self>;
    fn serialize(&self) -> Cow<'_, [u8]>;
}

struct ItemMetadata {
    path: PathBuf,
}
#[derive(Debug)]
struct ItemInfo {
    hash: Hash,
    times: u8,
    name: String,
}
