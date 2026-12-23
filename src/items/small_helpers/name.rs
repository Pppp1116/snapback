use std::ffi::{OsStr, OsString};
use std::fmt::Display;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::random::SystemRng;

use crate::items::small_helpers::error::{Result, SnapError};
use crate::items::small_helpers::tmp::random_bytes;

#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) struct Natural;
#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) struct Randomized;

#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) struct FileName<State = Natural> {
    name: OsString,
    phantom: PhantomData<State>,
}

impl<T> Display for FileName<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name.display())
    }
}
impl FileName<Natural> {
    pub(crate) fn new(name: impl Into<OsString>) -> Result<Self> {
        let name = name.into();
        let bytes = name.as_bytes();

        if bytes.is_empty()
            || bytes.contains(&b'\0')
            || bytes.contains(&b'/')
            || bytes == b"."
            || bytes == b".."
            || bytes.len() > 255
        {
            return Err(SnapError::InvalidFileName);
        }
        Ok(Self {
            name,
            phantom: PhantomData,
        })
    }
    pub(crate) fn randomize(self) -> FileName<Randomized> {
        let radom = u64::from_ne_bytes(random_bytes());
        let mut name = self.name;

        name.push(format!("-{radom:016x}"));

        FileName {
            name,
            phantom: PhantomData,
        }
    }
}
impl FileName<Randomized> {
    pub(crate) fn remove_suffix(self) -> Result<FileName<Natural>> {
        let name = self.name;
        let bytes = name.as_bytes();
        let len = bytes
            .len()
            .checked_sub(17)
            .ok_or(SnapError::ShortFileName)?;

        Ok(FileName {
            name: OsStr::from_bytes(&bytes[..len]).to_owned(),
            phantom: PhantomData,
        })
    }
}

impl TryFrom<&Path> for FileName<Natural> {
    type Error = SnapError;
    ///converts a path to a file_name to its normal state
    fn try_from(value: &Path) -> std::prelude::v1::Result<Self, Self::Error> {
        let name = value
            .file_name()
            .ok_or(SnapError::InvalidFileName)?
            .to_owned();

        Ok(Self {
            name,
            phantom: PhantomData,
        })
    }
}

impl Deref for FileName {
    type Target = OsString;
    fn deref(&self) -> &Self::Target {
        &self.name
    }
}

impl<T> AsRef<std::ffi::OsStr> for FileName<T> {
    fn as_ref(&self) -> &std::ffi::OsStr {
        &self.name
    }
}
impl<T> AsRef<Path> for FileName<T> {
    fn as_ref(&self) -> &Path {
        Path::new(&self.name)
    }
}

#[cfg(test)]
mod test {
    use std::ffi::OsString;

    use bolero::{TypeGenerator, ValueGenerator};

    use super::*;
    use crate::items::small_helpers::name::FileName;

    impl TypeGenerator for FileName<Natural> {
        fn generate<D: bolero::Driver>(driver: &mut D) -> Option<Self> {
            let bytes = <Vec<u8> as TypeGenerator>::generate(driver)?;
            let name = OsString::from_vec(bytes);

            let name = FileName::new(name).ok();

            name
        }
    }
    #[test]
    fn file_name_round() {
        bolero::check!()
            .with_type::<FileName<Natural>>()
            .cloned()
            .for_each(|name| -> Result<()> {
                let original = name.clone();
                let random = name.randomize();

                let removed = random.remove_suffix()?;

                assert_eq!(removed, original);

                Ok(())
            })
    }

    #[test]
    fn valid_name() {
        let generator = bolero::produce::<Vec<u8>>().map_gen(OsString::from_vec);
        bolero::check!()
            .with_generator(generator)
            .for_each(|name| match FileName::new(name) {
                Ok(valid) => {
                    let bytes = valid.as_bytes();

                    assert!(!bytes.is_empty());
                    assert!(!bytes.contains(&b'\0'));
                    assert!(!bytes.contains(&b'/'));
                    assert_ne!(bytes, b".");
                    assert_ne!(bytes, b"..");
                    assert!(bytes.len() <= 255);
                    assert_eq!(bytes, name.as_bytes());
                }
                Err(SnapError::InvalidFileName) => {
                    let bytes = name.as_bytes();

                    assert!(
                        bytes.is_empty()
                            || bytes.contains(&b'\0')
                            || bytes.contains(&b'/')
                            || bytes == b"."
                            || bytes == b".."
                            || bytes.len() > 255
                    );
                }
                Err(e) => panic!("Unexpected error: {e:?}"),
            })
    }
}
