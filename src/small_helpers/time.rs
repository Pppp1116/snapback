use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(test)]
use bolero::TypeGenerator;
use encode_macro::Encode;

use crate::small_helpers::decoding::Encode;
use crate::small_helpers::error::Result;

#[cfg_attr(test, derive(bolero::TypeGenerator))]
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
