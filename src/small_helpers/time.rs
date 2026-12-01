use std::fmt::{Display, write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(test)]
use bolero::TypeGenerator;
use chrono::{DateTime, Local};
use encode_macro::Encode;

use crate::small_helpers::decoding::Encode;
use crate::small_helpers::error::Result;

#[cfg_attr(test, derive(bolero::TypeGenerator))]
#[derive(Debug, Encode, PartialEq, Eq, Clone)]
pub(crate) struct Time(u64);

impl Time {
    pub(crate) fn current() -> Result<u64> {
        Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
    }
    pub(crate) fn time(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(self.0)
    }

    pub(crate) fn new() -> Result<Self> {
        let time = Time::current()?;

        Ok(Time(time))
    }
}

impl Display for Time {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let time: DateTime<Local> = self.time().into();

        write!(f, "{}", time.format("%d/%m/%Y %H:%M:%S"))
    }
}
