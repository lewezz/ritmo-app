use chrono::{SubsecRound, Utc};
use chrono_tz::Tz;
use ritmo_core::Timestamp;

pub trait Clock {
    fn now(&self) -> Timestamp;
    /// Zone where the user is now. May change while the app is running.
    fn timezone(&self) -> Tz;
}

/// Wall clock, rounded to the microseconds that storage keeps. The platform
/// knows how to find the current zone.
#[derive(Debug, Clone, Copy)]
pub struct SystemClock {
    pub timezone: fn() -> Tz,
}

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Utc::now().trunc_subsecs(6)
    }

    fn timezone(&self) -> Tz {
        (self.timezone)()
    }
}
