use crate::{CapturedText, DomainError, EventId, InboxItemId, NoteId, Revision, TaskId, Timestamp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InboxState {
    Pending,
    /// Turned into a task. The original text stays in the entry.
    ConvertedToTask(TaskId),
    /// Turned into an appointment, also keeping the text.
    ConvertedToEvent(EventId),
    ConvertedToNote(NoteId),
    Archived,
}

/// Something the user captured and has not necessarily clarified yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxItem {
    pub id: InboxItemId,
    pub text: CapturedText,
    pub state: InboxState,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub revision: Revision,
}

impl InboxItem {
    pub fn capture(id: InboxItemId, text: CapturedText, now: Timestamp) -> Self {
        Self {
            id,
            text,
            state: InboxState::Pending,
            created_at: now,
            updated_at: now,
            revision: 1,
        }
    }

    pub fn convert_to_task(&self, task: TaskId, now: Timestamp) -> Result<Self, DomainError> {
        self.transition(InboxState::Pending, InboxState::ConvertedToTask(task), now)
    }

    pub fn convert_to_event(&self, event: EventId, now: Timestamp) -> Result<Self, DomainError> {
        self.transition(
            InboxState::Pending,
            InboxState::ConvertedToEvent(event),
            now,
        )
    }

    pub fn convert_to_note(&self, note: NoteId, now: Timestamp) -> Result<Self, DomainError> {
        self.transition(InboxState::Pending, InboxState::ConvertedToNote(note), now)
    }

    pub fn archive(&self, now: Timestamp) -> Result<Self, DomainError> {
        self.transition(InboxState::Pending, InboxState::Archived, now)
    }

    pub fn unarchive(&self, now: Timestamp) -> Result<Self, DomainError> {
        self.transition(InboxState::Archived, InboxState::Pending, now)
    }

    fn transition(
        &self,
        from: InboxState,
        to: InboxState,
        now: Timestamp,
    ) -> Result<Self, DomainError> {
        if self.state != from {
            return Err(DomainError::InvalidTransition);
        }
        Ok(Self {
            state: to,
            updated_at: now,
            revision: self.revision + 1,
            ..self.clone()
        })
    }
}
