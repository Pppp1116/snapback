use std::array::TryFromSliceError;
use std::num::TryFromIntError;
use std::string::FromUtf8Error;
use std::time::SystemTimeError;

#[derive(thiserror::Error, Debug)]
pub enum SnapEror {
    #[error("slice error: 0")]
    Conversion(#[from] TryFromSliceError),
    #[error("system time: 0")]
    SystemTime(#[from] SystemTimeError),
    #[error("try from int error: 0")]
    IntError(#[from] TryFromIntError),
    #[error("utf8 :0")]
    Utf(#[from] FromUtf8Error),
    #[error("io error: 0")]
    Io(#[from] std::io::Error),

    #[error("operation aborted due to encoding error")]
    EncodeError,
}

pub type Result<T> = std::result::Result<T, SnapEror>;
