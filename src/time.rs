use crate::snapshot::Result;
use crate::snapshot::Serialization;
use std::borrow::Cow;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub struct Time(u64);

impl Serialization for Time {
    fn deserialize(source: &[u8]) -> Result<Self> {
        let num = u64::from_le_bytes(source.try_into()?);

        Ok(Time(num))
    }
    fn serialize(&self) -> Cow<'_, [u8]> {
        Cow::Owned(self.0.to_le_bytes().into())
    }
}

impl Time {
    pub fn time(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(self.0)
    }

    pub fn new() -> Result<Self> {
        let time = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();

        Ok(Time(time))
    }
}
