use std::fs::FileType;
use std::num::{ParseIntError, TryFromIntError};
use std::path::{PathBuf, StripPrefixError};
use std::string::FromUtf8Error;
use std::time::SystemTimeError;

use rustix::io::Errno;

use crate::items::small_helpers::name::FileName;

//This enum defines all the errors, produced by the program at any point.
#[derive(thiserror::Error)]
pub(crate) enum SnapError {
    #[error("EmptyDir")]
    EmptyDir,
    #[error("{0}")]
    CorruptedFile(String),
    #[error(transparent)]
    Errno(#[from] Errno),
    #[error("file_name too short")]
    ShortFileName,
    #[error("operation aborted due to encoding error")]
    EncodeError,
    #[error("empty file path found")]
    EmptyPath,
    #[error("destination already exists: 0")]
    DestinationAlreadyExists(PathBuf),
    #[error(transparent)]
    IntParseError(#[from] ParseIntError),
    #[error(transparent)]
    TryFromIntError(#[from] TryFromIntError),
    #[error(transparent)]
    IoError(#[from] std::io::Error),
    #[error("item in path {0} doesnt exist")]
    DestinationDoesntExist(PathBuf),
    #[error("invallid name")]
    InvalidFileName,
    #[error("invalid len {0}")]
    InvalidTextLen(u64),
    #[error("Mising home Dir")]
    NoHomeDir,

    #[error(transparent)]
    TomlSer(#[from] toml::ser::Error),
    #[error(transparent)]
    Toml(#[from] toml::de::Error),

    #[error(transparent)]
    Utf8(#[from] FromUtf8Error),
    #[error("ExpectedFolder but found ")]
    ExpectedFolder,

    #[error("expected file {0}")]
    ExpectedFile(PathBuf),
    #[error(transparent)]
    SystemTime(#[from] SystemTimeError),

    #[error("couldnt find ")]
    CoulntFind(FileName),
    #[error("ExpectedSymlink")]
    ExpectedSymlink,

    #[error(transparent)]
    StripPrefix(#[from] StripPrefixError),
}

pub(crate) type Result<T> = std::result::Result<T, SnapError>;

impl std::fmt::Debug for SnapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
