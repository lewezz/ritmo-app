use chrono_tz::Tz;

use crate::{DomainError, EventId, Revision, TaskId, TimeSpan, Timestamp, Title};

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
}

/// An appointment or a time block. Overlapping others is allowed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarEvent {
    pub id: EventId,
    pub content: EventDraft,
    /// Reversible, like in tasks: an event is never deleted.
    pub archived: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub revision: Revision,
}

impl CalendarEvent {
    pub fn create(id: EventId, content: EventDraft, now: Timestamp) -> Self {
        Self {
            id,
            content,
            archived: false,
            created_at: now,
            updated_at: now,
            revision: 1,
        }
    }

    pub fn edit(&self, content: EventDraft, now: Timestamp) -> Result<Self, DomainError> {
        if self.archived {
            return Err(DomainError::InvalidTransition);
        }
        Ok(Self {
            content,
            updated_at: now,
            revision: self.revision + 1,
            ..self.clone()
        })
    }

    pub fn archive(&self, now: Timestamp) -> Result<Self, DomainError> {
        self.set_archived(true, now)
    }

    pub fn unarchive(&self, now: Timestamp) -> Result<Self, DomainError> {
        self.set_archived(false, now)
    }

    fn set_archived(&self, archived: bool, now: Timestamp) -> Result<Self, DomainError> {
        if self.archived == archived {
            return Err(DomainError::InvalidTransition);
        }
        Ok(Self {
            archived,
            updated_at: now,
            revision: self.revision + 1,
            ..self.clone()
        })
    }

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
