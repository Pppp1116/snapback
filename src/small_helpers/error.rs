use std::array::TryFromSliceError;
use std::ffi::OsString;
use std::fs::FileType;
use std::num::{ParseIntError, TryFromIntError};
use std::path::{PathBuf, StripPrefixError};
use std::string::FromUtf8Error;
use std::time::SystemTimeError;

use rustix::io::Errno;

//This enum defines all the errors, produced by the program at any point.
#[derive(thiserror::Error)]
pub(crate) enum SnapError {
    #[error("errno error: {0}")]
    Rustix(#[from] Errno),
    #[error("Expected a folder but found: {0:?}")]
    ExpectedFolder(FileType),
    #[error("invalid text len: {0}")]
    InvalidTextLen(u64),
    #[error("TomlDeserializer: {0}")]
    TomlDeserializer(#[from] toml::de::Error),
    #[error(transparent)]
    StripPrefix(#[from] StripPrefixError),
    #[error("there were no files named {0:?}")]
    NoFilesNamed(OsString),
    #[error("TomlSerializer")]
    TomlSerializer(#[from] toml::ser::Error),
    #[error("custom {0}")]
    Custom(&'static str),
    #[error("slice error: {0}")]
    Conversion(#[from] TryFromSliceError),
    #[error("system time: {0}")]
    SystemTime(#[from] SystemTimeError),
    #[error("try from int error: {0}")]
    IntError(#[from] TryFromIntError),
    #[error("utf8: {0}")]
    Utf(#[from] FromUtf8Error),
    #[error(transparent)]
    Io {
        #[from]
        source: std::io::Error,
    },
    #[error("file was currupted: {0}")]
    CorruptedFile(String),
    #[error("operation aborted due to encoding error")]
    EncodeError,
    #[error("empty file path found")]
    EmptyPath,
    #[error("invalid file name")]
    InvalidFileName,
    #[error("destination already exists: 0")]
    DestinationAlreadyExists(PathBuf),
    #[error(transparent)]
    IntParseError(#[from] ParseIntError),
}

pub(crate) type Result<T> = std::result::Result<T, SnapError>;

impl std::fmt::Debug for SnapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
