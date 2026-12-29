use chrono::NaiveDate;
use chrono_tz::Tz;

use crate::{DomainError, Timestamp};

/// Estimated duration in minutes. "No estimate" is `Option::None`, never zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Estimate(u16);

impl Estimate {
    /// One day. Anything longer is a project, not an action.
    pub const MAX_MINUTES: u16 = 24 * 60;

    pub fn from_minutes(minutes: u32) -> Result<Self, DomainError> {
        match u16::try_from(minutes) {
            Ok(m) if (1..=Self::MAX_MINUTES).contains(&m) => Ok(Self(m)),
            _ => Err(DomainError::EstimateOutOfRange {
                max: Self::MAX_MINUTES,
            }),
        }
    }

    pub fn minutes(self) -> u16 {
        self.0
    }
}

/// A whole calendar date in an explicit zone. As a deadline, it expires when
/// `date` ends in `timezone`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalDay {
    pub date: NaiveDate,
    pub timezone: Tz,
}

impl LocalDay {
    /// Calendar days from "today" (in this date's own zone) to this date.
    /// Negative when it has passed. Counts dates, not 24 h blocks, so DST is irrelevant.
    pub fn days_left(&self, now: Timestamp) -> i64 {
        let today = now.with_timezone(&self.timezone).date_naive();
        self.date.signed_duration_since(today).num_days()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use chrono_tz::Europe::Madrid;

    fn due(y: i32, m: u32, d: u32) -> LocalDay {
        LocalDay {
            date: NaiveDate::from_ymd_opt(y, m, d).unwrap(),
            timezone: Madrid,
        }
    }

    #[test]
    fn estimate_is_positive_and_bounded() {
        assert!(Estimate::from_minutes(0).is_err());
        assert_eq!(Estimate::from_minutes(1).unwrap().minutes(), 1);
        assert_eq!(Estimate::from_minutes(1440).unwrap().minutes(), 1440);
        assert!(Estimate::from_minutes(1441).is_err());
        assert!(Estimate::from_minutes(u32::MAX).is_err());
    }

    #[test]
    fn a_day_deadline_expires_at_the_end_of_the_local_date() {
        // 22:59 UTC on 31 Dec is still 23:59 in Madrid; one minute later it is New Year.
        let last_minute = Utc.with_ymd_and_hms(2026, 12, 31, 22, 59, 0).unwrap();
        let new_year = Utc.with_ymd_and_hms(2026, 12, 31, 23, 0, 0).unwrap();
        assert_eq!(due(2026, 12, 31).days_left(last_minute), 0);
        assert_eq!(due(2026, 12, 31).days_left(new_year), -1);
    }

    #[test]
    fn days_are_counted_across_a_dst_change() {
        // Madrid springs forward on 2027-03-28: that local day lasts 23 hours.
        let eve = Utc.with_ymd_and_hms(2027, 3, 27, 22, 30, 0).unwrap();
        assert_eq!(due(2027, 3, 28).days_left(eve), 1);
        assert_eq!(due(2027, 3, 29).days_left(eve), 2);
    }
}
