use crate::{CapturedText, NoteId, ProjectId, Record, Title};

/// The fields of a note the user can write. Only the text is required.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteDraft {
    pub title: Option<Title>,
    /// Plain text, kept exactly as typed.
    pub body: CapturedText,
    pub project: Option<ProjectId>,
}

pub type Note = Record<NoteId, NoteDraft>;
