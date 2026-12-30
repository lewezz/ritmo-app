use chrono::{Duration, NaiveDate};
use chrono_tz::Tz;

use crate::{EventId, Record, TaskId, TimeSpan, Title, local_instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// An appointment: happens at that time whatever the plan is.
    Fixed,
    /// Time reserved to work, usually on one task.
    Planned(Option<TaskId>),
}

/// How often an appointment happens. Only fixed numbers of days: a date like
/// the 31st, which some months do not have, needs no rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Every {
    Day,
    Week,
    TwoWeeks,
}

impl Every {
    pub const ALL: [Every; 3] = [Every::Day, Every::Week, Every::TwoWeeks];

    pub fn days(self) -> u16 {
        match self {
            Every::Day => 1,
            Every::Week => 7,
            Every::TwoWeeks => 14,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repeat {
    pub every: Every,
    /// Last date it can happen, included. The first one always happens.
    pub until: Option<NaiveDate>,
    /// Dates taken out by the user.
    pub skipped: Vec<NaiveDate>,
}

/// The fields of a calendar event the user can write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventDraft {
    pub title: Title,
    pub span: TimeSpan,
    /// Zone where it was written. The instants do not depend on it.
    pub timezone: Tz,
    pub kind: EventKind,
    pub details: String,
    /// Remind the user this long before the start.
    pub remind_minutes: Option<u16>,
    /// `span` is then the first time.
    pub repeat: Option<Repeat>,
}

/// An appointment or a time block. Overlapping others is allowed.
pub type CalendarEvent = Record<EventId, EventDraft>;

impl CalendarEvent {
    /// Task this time is reserved for.
    pub fn task(&self) -> Option<TaskId> {
        match self.content.kind {
            EventKind::Fixed => None,
            EventKind::Planned(task) => task,
        }
    }

    /// Date it starts, where it was written.
    pub fn date(&self) -> NaiveDate {
        let start = self.content.span.start();
        start.with_timezone(&self.content.timezone).date_naive()
    }

    /// The times it happens within `range`, in order: each one is this same
    /// event with its own span. The clock shows the same time in all of them.
    /// Archived events have none.
    pub fn times_in(&self, range: TimeSpan) -> Vec<Self> {
        let first = self.content.span;
        if self.archived {
            return Vec::new();
        }
        let Some(repeat) = &self.content.repeat else {
            let own = first.overlaps(&range).then(|| self.clone());
            return own.into_iter().collect();
        };
        let (date, zone) = (self.date(), self.content.timezone);
        let time = first.start().with_timezone(&zone).time();
        let step = i64::from(repeat.every.days());
        // One less, because a day can last 23 hours.
        let gone = (range.start() - first.duration() - first.start()).num_days() / step - 1;
        let mut found = Vec::new();
        for index in gone.max(0).. {
            let Some(date) = date.checked_add_signed(Duration::days(index * step)) else {
                break;
            };
            let start = match index {
                0 => first.start(),
                _ => local_instant(date, time, zone),
            };
            let over = index > 0 && repeat.until.is_some_and(|until| date > until);
            if over || start >= range.end() {
                break;
            }
            let Ok(span) = TimeSpan::new(start, start + first.duration()) else {
                break;
            };
            if span.overlaps(&range) && !repeat.skipped.contains(&date) {
                let mut time = self.clone();
                time.content.span = span;
                found.push(time);
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone, Utc};

    /// From Monday 22 March 2027, 9:00 to 10:00 in Madrid.
    fn weekly(repeat: Repeat) -> CalendarEvent {
        let start = Utc.with_ymd_and_hms(2027, 3, 22, 8, 0, 0).unwrap();
        let draft = EventDraft {
            title: Title::new("Class").unwrap(),
            span: TimeSpan::new(start, start + Duration::hours(1)).unwrap(),
            timezone: chrono_tz::Europe::Madrid,
            kind: EventKind::Fixed,
            details: String::new(),
            remind_minutes: None,
            repeat: Some(repeat),
        };
        CalendarEvent::create(EventId::random(), draft, start)
    }

    fn date(month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, month, day).unwrap()
    }

    fn dates(event: &CalendarEvent, from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
        let zone = chrono_tz::Europe::Madrid;
        let start = TimeSpan::of_day(from, zone).start();
        let range = TimeSpan::new(start, TimeSpan::of_day(to, zone).end()).unwrap();
        event.times_in(range).iter().map(Record::date).collect()
    }

    #[test]
    fn a_series_keeps_the_clock_and_respects_its_limits() {
        let every = Every::Week;
        let class = weekly(Repeat {
            every,
            until: Some(date(4, 19)),
            skipped: vec![date(4, 5)],
        });
        // The clocks change on 28 March.
        let all = dates(&class, date(1, 1), date(12, 31));
        assert_eq!(all, [date(3, 22), date(3, 29), date(4, 12), date(4, 19)]);
        let day = TimeSpan::of_day(date(3, 29), chrono_tz::Europe::Madrid);
        let [time] = &class.times_in(day)[..] else {
            panic!("one expected")
        };
        let seven = Utc.with_ymd_and_hms(2027, 3, 29, 7, 0, 0).unwrap();
        assert_eq!(time.content.span.start(), seven);
        assert_eq!(time.content.span.duration(), Duration::hours(1));
        assert_eq!(time.id, class.id);
        // Nothing on the other days, nor once archived.
        assert!(dates(&class, date(3, 30), date(4, 4)).is_empty());
        let archived = class.archive(day.start()).unwrap();
        assert!(dates(&archived, date(1, 1), date(12, 31)).is_empty());
    }

    #[test]
    fn a_series_without_end_reaches_far_dates() {
        for every in Every::ALL {
            let class = weekly(Repeat {
                every,
                until: None,
                skipped: vec![],
            });
            let days = i64::from(every.days());
            for times in [1, 40, 2000] {
                let day = date(3, 22) + Duration::days(days * times);
                assert_eq!(dates(&class, day, day), [day], "{every:?} {times}");
            }
        }
    }

    #[test]
    fn a_time_that_crosses_midnight_is_found_on_both_dates() {
        let mut night = weekly(Repeat {
            every: Every::Day,
            until: None,
            skipped: vec![],
        });
        let start = Utc.with_ymd_and_hms(2027, 3, 22, 22, 0, 0).unwrap();
        night.content.span = TimeSpan::new(start, start + Duration::hours(3)).unwrap();
        let found = dates(&night, date(5, 10), date(5, 10));
        assert_eq!(found, [date(5, 9), date(5, 10)]);
    }

    #[test]
    fn archived_events_must_be_restored_before_editing() {
        let now = Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap();
        let draft = EventDraft {
            title: Title::new("Dentist").unwrap(),
            span: TimeSpan::new(now, now + Duration::hours(1)).unwrap(),
            timezone: chrono_tz::Europe::Madrid,
            kind: EventKind::Fixed,
            details: String::new(),
            remind_minutes: None,
            repeat: None,
        };
        let event = CalendarEvent::create(EventId::random(), draft.clone(), now);
        let archived = event.archive(now).unwrap();
        assert!(archived.edit(draft.clone(), now).is_err());
        assert!(archived.archive(now).is_err());
        let back = archived.unarchive(now).unwrap();
        assert_eq!((back.archived, back.revision), (false, 3));
        assert!(back.edit(draft, now).is_ok());
    }
}
