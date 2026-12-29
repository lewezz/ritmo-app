//! Domain types and rules for Ritmo.
//!
//! This crate knows nothing about persistence, network, Apple frameworks or UI.
#![forbid(unsafe_code)]

mod error;
mod ids;
mod inbox;
mod plan;
mod task;
mod text;
mod values;

pub use error::DomainError;
pub use ids::{InboxItemId, TaskId};
pub use inbox::{InboxItem, InboxState};
pub use plan::{
    Attention, Capacity, DailyPlan, LeftOut, PROVISIONAL_MINUTES, PlanItem, PlanItemState,
    PlanMode, PlanningInput, PlanningProposal, Rank, Suggestion, is_available, propose,
};
pub use task::{Task, TaskDraft, TaskState};
pub use text::{CapturedText, Title};
pub use values::{Estimate, LocalDay};

/// Instants are always UTC; calendar dates carry their own time zone.
pub type Timestamp = chrono::DateTime<chrono::Utc>;

/// Counts the writes made to a record. Used to detect that it changed since it was read.
pub type Revision = u32;
