use std::path::PathBuf;

#[cfg(test)]
use bolero::TypeGenerator;
#[cfg(test)]
use bolero::generator::*;
use encode_macro::Encode;

use crate::items::small_helpers::decoding::Encode;
use crate::items::small_helpers::error::{Result, SnapError};
use crate::items::small_helpers::time::Time;

//Metadata related to an File
#[derive(Debug, Encode, PartialEq, Eq, Clone)]
#[cfg_attr(test, derive(TypeGenerator))]
struct ItemMetadata {
    #[cfg_attr(test, generator(produce::<String>().map_gen(PathBuf::from)))]
    path: PathBuf,
    time: Time,
}

impl ItemMetadata {
    pub(crate) fn new(path: impl Into<PathBuf>) -> Result<Self> {
        let time = Time::new()?;
        let path = path.into();

        if path.is_empty() {
            return Err(SnapError::EmptyPath);
        }

        Ok(Self {
            path,
            time,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::items::metadata::ItemMetadata;
    use crate::items::small_helpers::decoding::Encode;
    use crate::items::small_helpers::time::Time;

    #[test]
    fn derive_macro() {
        let path = Path::new("banana/vanana");
        let meta = ItemMetadata {
            path: path.to_path_buf(),
            time: Time::new().unwrap(),
        };
        let mut vec = Vec::new();
        meta.encode(&mut vec).unwrap();

        let from_b = ItemMetadata::decode(&mut vec.as_slice()).unwrap();
        assert_eq!(meta, from_b)
    }
}
