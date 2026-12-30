//! Domain types and rules for Ritmo.
//!
//! This crate knows nothing about persistence, network, Apple frameworks or UI.
#![forbid(unsafe_code)]

mod error;
mod event;
mod focus;
mod ids;
mod inbox;
mod note;
mod plan;
mod project;
mod record;
mod reminder;
mod routine;
mod search;
mod task;
mod text;
mod time;
mod values;

pub use error::DomainError;
pub use event::{CalendarEvent, EventDraft, EventKind, Every, Repeat};
pub use focus::{FocusSession, FocusState};
pub use ids::{EventId, FocusId, InboxItemId, NoteId, ProjectId, RoutineId, TaskId};
pub use inbox::{InboxItem, InboxState};
pub use note::{Note, NoteDraft};
pub use plan::{
    Attention, Capacity, DailyPlan, LeftOut, PROVISIONAL_MINUTES, PlanItem, PlanItemState,
    PlanMode, PlanningInput, PlanningProposal, Rank, Suggestion, is_available, propose,
};
pub use project::{Project, ProjectDraft, ProjectState};
pub use record::Record;
pub use reminder::{Reminder, ReminderInput, ReminderSubject, ReminderTime, reminders};
pub use routine::{Routine, RoutineDraft, RoutineMark, RoutineRecord, Weekdays};
pub use search::Query;
pub use task::{Task, TaskDraft, TaskState};
pub use text::{CapturedText, Title};
pub use time::{Due, TimeSpan, WorkHours, local_instant};
pub use values::{Estimate, LocalDay};

/// Instants are always UTC; calendar dates carry their own time zone.
pub type Timestamp = chrono::DateTime<chrono::Utc>;

/// Counts the writes made to a record. Used to detect that it changed since it was read.
pub type Revision = u32;
