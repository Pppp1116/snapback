use std::array::TryFromSliceError;
use std::backtrace::Backtrace;
use std::num::TryFromIntError;
use std::string::FromUtf8Error;
use std::time::SystemTimeError;

#[derive(thiserror::Error)]
pub enum SnapEror {
    #[error("TomlDeserializer: {0}")]
    TomlDeserializer(#[from] toml::de::Error),

    #[error("TomlSerializer")]
    TomlSerializer(#[from] toml::ser::Error),
    #[error("custom {0}")]
    Custom(String),
    #[error("slice error: {0}")]
    Conversion(#[from] TryFromSliceError),
    #[error("system time: {0}")]
    SystemTime(#[from] SystemTimeError),
    #[error("try from int error: {0}")]
    IntError(#[from] TryFromIntError),
    #[error("utf8: {0}")]
    Utf(#[from] FromUtf8Error),
    #[error("IO error: {source}\n \n{backtrace}")]
    Io {
        #[from]
        source: std::io::Error,
        backtrace: Backtrace,
    },
    #[error("file was currupted: {0}")]
    CorruptedFile(String),
    #[error("operation aborted due to encoding error")]
    EncodeError,
    #[error("empty file path found")]
    EmptyPath,
}

pub type Result<T> = std::result::Result<T, SnapEror>;

impl std::fmt::Debug for SnapEror {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
