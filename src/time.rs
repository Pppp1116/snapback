use crate::decoding::Encode;
use crate::error::Result;
use encode_macro::Encode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Encode, PartialEq, Eq, Clone)]
pub struct Time(u64);

impl Time {
    pub fn current() -> Result<u64> {
        Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
    }
    pub fn time(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(self.0)
    }

    pub fn new() -> Result<Self> {
        let time = Time::current()?;

        Ok(Time(time))
    }
}
