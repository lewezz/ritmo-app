use crate::{DomainError, Revision, Timestamp};

/// Something the user keeps: its content plus what every kind has in common.
/// Archiving is reversible; nothing is deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record<I, D> {
    pub id: I,
    pub content: D,
    pub archived: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub revision: Revision,
}

impl<I: Clone, D: Clone> Record<I, D> {
    pub fn create(id: I, content: D, now: Timestamp) -> Self {
        Self {
            id,
            content,
            archived: false,
            created_at: now,
            updated_at: now,
            revision: 1,
        }
    }

    pub fn edit(&self, content: D, now: Timestamp) -> Result<Self, DomainError> {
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
}
