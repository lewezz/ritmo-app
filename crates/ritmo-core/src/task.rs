use crate::{DomainError, Due, Estimate, LocalDay, ProjectId, Revision, TaskId, Timestamp, Title};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    Open,
    Completed {
        at: Timestamp,
    },
    /// Reversible. Remembers whether the task was already completed.
    Archived {
        completed_at: Option<Timestamp>,
    },
}

/// The fields of a task the user can write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskDraft {
    pub title: Title,
    /// First concrete step, in the user's own words.
    pub next_action: Option<String>,
    pub details: String,
    pub estimate: Option<Estimate>,
    pub due: Option<Due>,
    pub important: bool,
    /// Postponed until this date. Never changes the deadline.
    pub not_before: Option<LocalDay>,
    /// What is missing to go on. While it is set, the task is waiting.
    pub waiting_for: Option<String>,
    pub project: Option<ProjectId>,
    /// When to remind the user, only once.
    pub remind_at: Option<Timestamp>,
}

impl TaskDraft {
    pub fn titled(title: Title) -> Self {
        Self {
            title,
            next_action: None,
            details: String::new(),
            estimate: None,
            due: None,
            important: false,
            not_before: None,
            waiting_for: None,
            project: None,
            remind_at: None,
        }
    }

    fn normalized(mut self) -> Self {
        let trimmed =
            |text: Option<String>| text.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
        self.next_action = trimmed(self.next_action);
        self.waiting_for = trimmed(self.waiting_for);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub content: TaskDraft,
    pub state: TaskState,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub revision: Revision,
}

impl Task {
    pub fn create(id: TaskId, content: TaskDraft, now: Timestamp) -> Self {
        Self {
            id,
            content: content.normalized(),
            state: TaskState::Open,
            created_at: now,
            updated_at: now,
            revision: 1,
        }
    }

    pub fn edit(&self, content: TaskDraft, now: Timestamp) -> Result<Self, DomainError> {
        if matches!(self.state, TaskState::Archived { .. }) {
            return Err(DomainError::InvalidTransition);
        }
        Ok(Self {
            content: content.normalized(),
            ..self.touched(self.state, now)
        })
    }

    pub fn complete(&self, now: Timestamp) -> Result<Self, DomainError> {
        match self.state {
            TaskState::Open => Ok(self.touched(TaskState::Completed { at: now }, now)),
            _ => Err(DomainError::InvalidTransition),
        }
    }

    pub fn reopen(&self, now: Timestamp) -> Result<Self, DomainError> {
        match self.state {
            TaskState::Completed { .. } => Ok(self.touched(TaskState::Open, now)),
            _ => Err(DomainError::InvalidTransition),
        }
    }

    pub fn archive(&self, now: Timestamp) -> Result<Self, DomainError> {
        let completed_at = match self.state {
            TaskState::Open => None,
            TaskState::Completed { at } => Some(at),
            TaskState::Archived { .. } => return Err(DomainError::InvalidTransition),
        };
        Ok(self.touched(TaskState::Archived { completed_at }, now))
    }

    /// Returns to the state the task had before being archived.
    pub fn unarchive(&self, now: Timestamp) -> Result<Self, DomainError> {
        match self.state {
            TaskState::Archived { completed_at: None } => Ok(self.touched(TaskState::Open, now)),
            TaskState::Archived {
                completed_at: Some(at),
            } => Ok(self.touched(TaskState::Completed { at }, now)),
            _ => Err(DomainError::InvalidTransition),
        }
    }

    fn touched(&self, state: TaskState, now: Timestamp) -> Self {
        Self {
            state,
            updated_at: now,
            revision: self.revision + 1,
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone, Utc};

    fn at(minutes: i64) -> Timestamp {
        Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap() + Duration::minutes(minutes)
    }

    fn task() -> Task {
        let draft = TaskDraft {
            next_action: Some("  Open the bill ".into()),
            ..TaskDraft::titled(Title::new("Pay the bill").unwrap())
        };
        Task::create(TaskId::random(), draft, at(0))
    }

    #[test]
    fn next_action_is_trimmed_and_blank_means_none() {
        assert_eq!(task().content.next_action.as_deref(), Some("Open the bill"));
        let blank = TaskDraft {
            next_action: Some("  ".into()),
            ..task().content
        };
        assert_eq!(task().edit(blank, at(1)).unwrap().content.next_action, None);
    }

    #[test]
    fn complete_and_reopen() {
        let done = task().complete(at(5)).unwrap();
        assert_eq!(done.state, TaskState::Completed { at: at(5) });
        assert_eq!(done.revision, 2);
        assert_eq!(done.complete(at(6)), Err(DomainError::InvalidTransition));
        assert_eq!(done.reopen(at(6)).unwrap().state, TaskState::Open);
        assert_eq!(task().reopen(at(1)), Err(DomainError::InvalidTransition));
    }

    #[test]
    fn unarchive_restores_the_previous_state() {
        let open = task().archive(at(1)).unwrap().unarchive(at(2)).unwrap();
        assert_eq!(open.state, TaskState::Open);

        let done = task().complete(at(1)).unwrap();
        let back = done.archive(at(2)).unwrap().unarchive(at(3)).unwrap();
        assert_eq!(back.state, TaskState::Completed { at: at(1) });
    }

    #[test]
    fn archived_tasks_cannot_be_edited_or_completed() {
        let archived = task().archive(at(1)).unwrap();
        let content = archived.content.clone();
        assert!(archived.edit(content, at(2)).is_err());
        assert!(archived.complete(at(2)).is_err());
        assert!(archived.archive(at(2)).is_err());
    }
}
