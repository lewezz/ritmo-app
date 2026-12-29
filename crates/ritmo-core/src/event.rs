use chrono_tz::Tz;

use crate::{EventId, Record, TaskId, TimeSpan, Title};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// An appointment: happens at that time whatever the plan is.
    Fixed,
    /// Time reserved to work, usually on one task.
    Planned(Option<TaskId>),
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone, Utc};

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
