//! Intervals and the conversion between wall clocks and instants.

use chrono::{Duration, NaiveDate, NaiveTime, TimeZone};
use chrono_tz::Tz;

use crate::{DomainError, LocalDay, Timestamp};

/// Instant at which clocks in `timezone` show this date and time.
///
/// When clocks go back and the time happens twice, it is the first one. When
/// they go forward and it never happens, it moves forward by what was skipped:
/// 02:30 becomes 03:30.
pub fn local_instant(date: NaiveDate, time: NaiveTime, timezone: Tz) -> Timestamp {
    let wall = date.and_time(time);
    if let Some(at) = timezone.from_local_datetime(&wall).earliest() {
        return at.to_utc();
    }
    // Count from the last hour before the gap. No zone has skipped over a day.
    (1..=48)
        .map(Duration::hours)
        .find_map(|back| {
            let before = timezone.from_local_datetime(&(wall - back)).latest()?;
            Some(before.to_utc() + back)
        })
        .unwrap_or_else(|| wall.and_utc())
}

/// A non-empty range of time. Its end is not part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSpan {
    start: Timestamp,
    end: Timestamp,
}

impl TimeSpan {
    pub fn new(start: Timestamp, end: Timestamp) -> Result<Self, DomainError> {
        if start < end {
            Ok(Self { start, end })
        } else {
            Err(DomainError::EndsBeforeStart)
        }
    }

    /// The whole local date, which lasts 23 or 25 hours when clocks change.
    pub fn of_day(date: NaiveDate, timezone: Tz) -> Self {
        let start = local_instant(date, NaiveTime::MIN, timezone);
        let end = date
            .succ_opt()
            .map(|next| local_instant(next, NaiveTime::MIN, timezone))
            .filter(|end| *end > start)
            .unwrap_or(start + Duration::days(1));
        Self { start, end }
    }

    pub fn start(&self) -> Timestamp {
        self.start
    }

    pub fn end(&self) -> Timestamp {
        self.end
    }

    pub fn duration(&self) -> Duration {
        self.end - self.start
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    /// The part of this span inside `other`.
    pub fn clipped_to(&self, other: &Self) -> Option<Self> {
        Self::new(self.start.max(other.start), self.end.min(other.end)).ok()
    }

    /// What is left of the span from `now` on.
    pub fn after(&self, now: Timestamp) -> Option<Self> {
        Self::new(self.start.max(now), self.end).ok()
    }

    /// The parts not covered by any of `busy`, in order. Overlapping busy
    /// spans are only removed once.
    pub fn without(&self, busy: &[TimeSpan]) -> Vec<TimeSpan> {
        let mut busy: Vec<_> = busy.iter().filter_map(|b| b.clipped_to(self)).collect();
        busy.sort();
        let mut free = Vec::new();
        let mut from = self.start;
        for span in busy {
            free.extend(Self::new(from, span.start));
            from = from.max(span.end);
        }
        free.extend(Self::new(from, self.end));
        free
    }
}

/// Hours of a day set aside for tasks, as minutes of the wall clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkHours {
    start: u16,
    end: u16,
}

impl WorkHours {
    /// Midnight at the end of the day.
    pub const END_OF_DAY: u16 = 24 * 60;

    pub fn new(start: u32, end: u32) -> Result<Self, DomainError> {
        match (u16::try_from(start), u16::try_from(end)) {
            (Ok(start), Ok(end)) if start < end && end <= Self::END_OF_DAY => {
                Ok(Self { start, end })
            }
            _ => Err(DomainError::EndsBeforeStart),
        }
    }

    pub fn start(self) -> u16 {
        self.start
    }

    pub fn end(self) -> u16 {
        self.end
    }

    /// `None` if a clock change leaves nothing of them.
    pub fn on(self, date: NaiveDate, timezone: Tz) -> Option<TimeSpan> {
        let at = |minutes: u16| {
            NaiveTime::from_num_seconds_from_midnight_opt(u32::from(minutes) * 60, 0)
                .map(|time| local_instant(date, time, timezone))
        };
        let end = at(self.end).unwrap_or_else(|| TimeSpan::of_day(date, timezone).end);
        TimeSpan::new(at(self.start)?, end).ok()
    }
}

/// Deadline: a whole date, or a time of that date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Due {
    pub day: LocalDay,
    /// `None` means the end of the date.
    pub time: Option<NaiveTime>,
}

impl From<LocalDay> for Due {
    fn from(day: LocalDay) -> Self {
        Self { day, time: None }
    }
}

impl Due {
    /// First instant at which it is overdue.
    pub fn expires(&self) -> Timestamp {
        let LocalDay { date, timezone } = self.day;
        match self.time {
            Some(time) => local_instant(date, time, timezone),
            None => TimeSpan::of_day(date, timezone).end,
        }
    }

    pub fn is_overdue(&self, now: Timestamp) -> bool {
        self.expires() <= now
    }

    /// Dates from today to the deadline. A whole date is counted in its own
    /// zone; a time is an instant, so it is counted where the user is.
    pub fn days_left(&self, now: Timestamp, timezone: Tz) -> i64 {
        match self.time {
            None => self.day.days_left(now),
            Some(_) => {
                let date = |at: Timestamp| at.with_timezone(&timezone).date_naive();
                (date(self.expires()) - date(now)).num_days()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use chrono_tz::{America::Santiago, Europe::Madrid};

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn time(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> Timestamp {
        Utc.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
    }

    fn span(from: u32, to: u32) -> TimeSpan {
        let at = |minute| utc(2026, 12, 28, 0, 0) + Duration::minutes(i64::from(minute));
        TimeSpan::new(at(from), at(to)).unwrap()
    }

    #[test]
    fn a_skipped_time_moves_forward() {
        // Madrid jumps from 02:00 to 03:00 (01:00 UTC).
        let at = local_instant(date(2027, 3, 28), time(2, 30), Madrid);
        assert_eq!(at, utc(2027, 3, 28, 1, 30));
        assert_eq!(at.with_timezone(&Madrid).time(), time(3, 30));
    }

    #[test]
    fn a_repeated_time_is_the_first_one() {
        // Madrid goes back from 03:00 to 02:00 at 01:00 UTC.
        let at = local_instant(date(2027, 10, 31), time(2, 30), Madrid);
        assert_eq!(at, utc(2027, 10, 31, 0, 30));
    }

    #[test]
    fn days_last_what_the_clock_says() {
        let hours = |day, zone| TimeSpan::of_day(day, zone).duration().num_hours();
        assert_eq!(hours(date(2026, 12, 28), Madrid), 24);
        assert_eq!(hours(date(2027, 3, 28), Madrid), 23);
        assert_eq!(hours(date(2027, 10, 31), Madrid), 25);
        // Santiago changes at midnight: 2026-09-06 starts at 01:00.
        let day = TimeSpan::of_day(date(2026, 9, 6), Santiago);
        assert_eq!(day.duration().num_hours(), 23);
        assert_eq!(day.start().with_timezone(&Santiago).time(), time(1, 0));
        assert_eq!(
            TimeSpan::of_day(date(2026, 9, 5), Santiago).end(),
            day.start()
        );
    }

    #[test]
    fn spans_are_never_empty() {
        let at = utc(2026, 12, 28, 9, 0);
        assert_eq!(TimeSpan::new(at, at), Err(DomainError::EndsBeforeStart));
        assert!(!span(0, 10).overlaps(&span(10, 20)));
        assert!(span(0, 11).overlaps(&span(10, 20)));
    }

    #[test]
    fn overlapping_busy_time_is_removed_once() {
        let busy = [span(30, 60), span(20, 40), span(25, 30), span(90, 200)];
        assert_eq!(span(0, 100).without(&busy), [span(0, 20), span(60, 90)]);
        assert_eq!(span(0, 100).without(&[]), [span(0, 100)]);
        assert_eq!(span(30, 50).without(&[span(0, 90)]), []);
    }

    #[test]
    fn work_hours_follow_the_wall_clock() {
        assert!(WorkHours::new(540, 540).is_err());
        assert!(WorkHours::new(0, 1441).is_err());
        let night = WorkHours::new(60, 240).unwrap();
        let hours = |day| night.on(day, Madrid).unwrap().duration().num_hours();
        assert_eq!(hours(date(2026, 12, 28)), 3);
        assert_eq!(hours(date(2027, 3, 28)), 2);
        assert_eq!(hours(date(2027, 10, 31)), 4);
        let late = WorkHours::new(23 * 60, 24 * 60).unwrap();
        let end = late.on(date(2026, 12, 31), Madrid).unwrap().end();
        assert_eq!(end, utc(2026, 12, 31, 23, 0));
    }

    #[test]
    fn a_timed_deadline_expires_at_its_time() {
        let day = LocalDay {
            date: date(2026, 12, 28),
            timezone: Madrid,
        };
        let timed = Due {
            day,
            time: Some(time(10, 0)),
        };
        assert!(!timed.is_overdue(utc(2026, 12, 28, 8, 59)));
        assert!(timed.is_overdue(utc(2026, 12, 28, 9, 0)));
        assert!(!Due::from(day).is_overdue(utc(2026, 12, 28, 22, 59)));
        assert!(Due::from(day).is_overdue(utc(2026, 12, 28, 23, 0)));
        // For someone in Auckland it is already 22:00 of the same date.
        let auckland = chrono_tz::Pacific::Auckland;
        let now = utc(2026, 12, 27, 12, 0);
        assert_eq!(timed.days_left(now, auckland), 0);
        assert_eq!(timed.days_left(now, Madrid), 1);
    }
}
