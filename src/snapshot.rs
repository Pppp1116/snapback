use crate::time::Time;
use blake3::Hash;
use std::array::TryFromSliceError;
use std::borrow::Cow;
use std::num::TryFromIntError;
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
struct ItemInfo<State = Unhashed> {
    hash_state: State,
    metadata: ItemMetadata,
    times: u32,
}

impl ItemInfo<Unhashed> {
    fn new(path: impl Into<PathBuf>) -> Result<Self> {
        let metadata = ItemMetadata::new(path)?;

        Ok(Self {
            hash_state: Unhashed,
            times: 0.try_into()?,
            metadata,
        })
    }
}
