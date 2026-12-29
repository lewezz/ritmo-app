use chrono::{Datelike, NaiveDate, NaiveTime, Weekday};

use crate::{DomainError, Record, RoutineId, Timestamp, Title};

/// Days of the week a routine is for. Never empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weekdays(u8);

impl Weekdays {
    /// From Monday to Sunday.
    pub const WEEK: [Weekday; 7] = [
        Weekday::Mon,
        Weekday::Tue,
        Weekday::Wed,
        Weekday::Thu,
        Weekday::Fri,
        Weekday::Sat,
        Weekday::Sun,
    ];
    pub const ALL: Self = Self(0b111_1111);
    pub const WORKING: Self = Self(0b001_1111);

    pub fn new(days: impl IntoIterator<Item = Weekday>) -> Result<Self, DomainError> {
        let bits = days
            .into_iter()
            .fold(0, |bits, day| bits | 1 << day.num_days_from_monday());
        Self::from_bits(bits)
    }

    /// Monday is the lowest bit.
    pub fn from_bits(bits: u8) -> Result<Self, DomainError> {
        if bits == 0 || bits > Self::ALL.0 {
            return Err(DomainError::NoWeekdays);
        }
        Ok(Self(bits))
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn contains(self, day: Weekday) -> bool {
        self.0 & (1 << day.num_days_from_monday()) != 0
    }

    pub fn iter(self) -> impl Iterator<Item = Weekday> {
        Self::WEEK
            .into_iter()
            .filter(move |day| self.contains(*day))
    }
}

/// "When I finish breakfast → review Today". The fields the user can write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutineDraft {
    /// Situation the user recognises. The app cannot detect it.
    pub cue: Title,
    pub action: Title,
    /// What to do on a bad day.
    pub minimum: Option<String>,
    pub weekdays: Weekdays,
    /// By the clock of wherever the user is.
    pub time: Option<NaiveTime>,
    /// Only has an effect with a time.
    pub remind: bool,
    /// A paused routine is not shown nor reminded.
    pub active: bool,
}

pub type Routine = Record<RoutineId, RoutineDraft>;

impl Routine {
    pub fn is_for(&self, date: NaiveDate) -> bool {
        !self.archived && self.content.active && self.content.weekdays.contains(date.weekday())
    }
}

/// What the user said about a routine on a date. Saying nothing is fine and
/// means nothing: there is no "missed".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutineMark {
    Done,
    Skipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutineRecord {
    pub routine: RoutineId,
    pub date: NaiveDate,
    pub mark: RoutineMark,
    pub recorded_at: Timestamp,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays_are_a_set_that_cannot_be_empty() {
        let days = Weekdays::new([Weekday::Sun, Weekday::Mon, Weekday::Mon]).unwrap();
        assert_eq!(days.bits(), 0b100_0001);
        assert!(days.iter().eq([Weekday::Mon, Weekday::Sun]));
        assert_eq!(Weekdays::new([]), Err(DomainError::NoWeekdays));
        assert!(Weekdays::from_bits(128).is_err());
        assert!(!Weekdays::WORKING.contains(Weekday::Sat));
    }
}
