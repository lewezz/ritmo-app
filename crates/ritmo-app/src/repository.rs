use std::path::Path;

use chrono::NaiveDate;
use ritmo_core::{
    CalendarEvent, Capacity, DailyPlan, EventDraft, EventId, FocusSession, InboxItem, InboxItemId,
    Note, NoteDraft, NoteId, Project, ProjectDraft, ProjectId, Record, Revision, Routine,
    RoutineDraft, RoutineId, RoutineMark, RoutineRecord, Task, TaskId, Timestamp, WorkHours,
};

use crate::RepositoryError;

type Result<T> = std::result::Result<T, RepositoryError>;

/// Replacement of the plan of one date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanChange {
    pub date: NaiveDate,
    /// Revision the caller read; `None` if there was no plan.
    pub expected: Option<Revision>,
    /// `None` removes the plan.
    pub plan: Option<DailyPlan>,
}

/// Storage of one kind of record. Archived ones are included.
pub trait Records<I, D> {
    fn all(&self) -> Result<Vec<Record<I, D>>>;
    fn get(&self, id: I) -> Result<Option<Record<I, D>>>;
    fn insert(&mut self, record: &Record<I, D>) -> Result<()>;
    fn update(&mut self, record: &Record<I, D>, expected: Revision) -> Result<()>;
}

/// A record of any kind, where the kind does not matter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnyRecord {
    Event(CalendarEvent),
    Note(Note),
    Project(Project),
    Routine(Routine),
}

impl From<Routine> for AnyRecord {
    fn from(routine: Routine) -> Self {
        Self::Routine(routine)
    }
}

impl From<CalendarEvent> for AnyRecord {
    fn from(event: CalendarEvent) -> Self {
        Self::Event(event)
    }
}

impl From<Note> for AnyRecord {
    fn from(note: Note) -> Self {
        Self::Note(note)
    }
}

impl From<Project> for AnyRecord {
    fn from(project: Project) -> Self {
        Self::Project(project)
    }
}

/// Storage port. Every method is atomic: it commits everything or changes nothing.
///
/// `expected` is the revision the caller read; if the stored one differs the
/// method fails with [`RepositoryError::Conflict`].
pub trait Repository:
    Records<EventId, EventDraft>
    + Records<NoteId, NoteDraft>
    + Records<ProjectId, ProjectDraft>
    + Records<RoutineId, RoutineDraft>
{
    /// Writes everything in a documented format other programs can read.
    fn export(&self, path: &Path, now: Timestamp) -> Result<()>;
    /// Writes a copy that can be restored.
    fn backup(&self, path: &Path) -> Result<()>;
    /// Makes the automatic backup of a date, unless it already exists.
    fn backup_of_day(&self, date: NaiveDate) -> Result<()>;
    /// Replaces everything with a backup, after checking it and keeping a copy
    /// of the current data.
    fn restore(&mut self, source: &Path, now: Timestamp) -> Result<()>;

    /// What was said about routines since `from`, that date included.
    fn routine_records(&self, from: NaiveDate) -> Result<Vec<RoutineRecord>>;

    /// Writes or removes what was said about a routine on a date, only if it
    /// still says `expected`.
    fn change_routine_record(
        &mut self,
        routine: RoutineId,
        date: NaiveDate,
        expected: Option<RoutineMark>,
        new: Option<&RoutineRecord>,
    ) -> Result<()>;

    fn inbox_items(&self) -> Result<Vec<InboxItem>>;
    fn inbox_item(&self, id: InboxItemId) -> Result<Option<InboxItem>>;
    fn insert_inbox_item(&mut self, item: &InboxItem) -> Result<()>;
    fn update_inbox_item(&mut self, item: &InboxItem, expected: Revision) -> Result<()>;

    fn tasks(&self) -> Result<Vec<Task>>;
    fn task(&self, id: TaskId) -> Result<Option<Task>>;
    fn insert_task(&mut self, task: &Task) -> Result<()>;
    /// Stores the task and, if given, the plan it belongs to.
    fn update_task(
        &mut self,
        task: &Task,
        expected: Revision,
        plan: Option<&PlanChange>,
    ) -> Result<()>;

    /// Stores the processed entry and its new task together.
    fn convert(&mut self, item: &InboxItem, expected: Revision, task: &Task) -> Result<()>;

    /// Restores the entry and removes the task, only if neither changed since.
    fn revert_conversion(
        &mut self,
        item: &InboxItem,
        expected_item: Revision,
        task: TaskId,
        expected_task: Revision,
    ) -> Result<()>;

    /// Stores the processed entry and the record made from it together.
    fn convert_to_record(
        &mut self,
        item: &InboxItem,
        expected: Revision,
        record: &AnyRecord,
    ) -> Result<()>;

    /// Restores the entry and removes the record, only if neither changed
    /// since: the record must still be at its own revision.
    fn revert_to_item(
        &mut self,
        item: &InboxItem,
        expected_item: Revision,
        record: &AnyRecord,
    ) -> Result<()>;

    fn plan(&self, date: NaiveDate) -> Result<Option<DailyPlan>>;
    fn change_plan(&mut self, change: &PlanChange) -> Result<()>;
    /// Available time and work hours of the most recent plan.
    fn last_settings(&self) -> Result<Option<(Capacity, Option<WorkHours>)>>;

    /// Last local date with a capture, some progress or planning.
    fn last_use(&self) -> Result<Option<NaiveDate>>;
    fn set_last_use(&mut self, date: NaiveDate) -> Result<()>;

    /// The focus session that is not finished. There is one at most.
    fn open_session(&self) -> Result<Option<FocusSession>>;
    fn insert_session(&mut self, session: &FocusSession) -> Result<()>;
    fn update_session(&mut self, session: &FocusSession, expected: Revision) -> Result<()>;

    fn last_review(&self) -> Result<Option<NaiveDate>>;
    fn set_last_review(&mut self, date: NaiveDate) -> Result<()>;

    /// Text typed in the capture field and not yet submitted.
    fn capture_draft(&self) -> Result<String>;
    fn set_capture_draft(&mut self, text: &str) -> Result<()>;
}
