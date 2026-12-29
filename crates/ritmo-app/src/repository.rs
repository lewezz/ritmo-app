use chrono::NaiveDate;
use ritmo_core::{
    CalendarEvent, Capacity, DailyPlan, EventId, InboxItem, InboxItemId, Revision, Task, TaskId,
    WorkHours,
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

/// Storage port. Every method is atomic: it commits everything or changes nothing.
///
/// `expected` is the revision the caller read; if the stored one differs the
/// method fails with [`RepositoryError::Conflict`].
pub trait Repository {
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

    /// Archived events included.
    fn events(&self) -> Result<Vec<CalendarEvent>>;
    fn event(&self, id: EventId) -> Result<Option<CalendarEvent>>;
    fn insert_event(&mut self, event: &CalendarEvent) -> Result<()>;
    fn update_event(&mut self, event: &CalendarEvent, expected: Revision) -> Result<()>;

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

    /// Stores the processed entry and its new appointment together.
    fn convert_to_event(
        &mut self,
        item: &InboxItem,
        expected: Revision,
        event: &CalendarEvent,
    ) -> Result<()>;

    /// Like [`Repository::revert_conversion`], for an appointment.
    fn revert_event_conversion(
        &mut self,
        item: &InboxItem,
        expected_item: Revision,
        event: EventId,
        expected_event: Revision,
    ) -> Result<()>;

    fn plan(&self, date: NaiveDate) -> Result<Option<DailyPlan>>;
    fn change_plan(&mut self, change: &PlanChange) -> Result<()>;
    /// Available time and work hours of the most recent plan.
    fn last_settings(&self) -> Result<Option<(Capacity, Option<WorkHours>)>>;

    /// Last local date with a capture, some progress or planning.
    fn last_use(&self) -> Result<Option<NaiveDate>>;
    fn set_last_use(&mut self, date: NaiveDate) -> Result<()>;

    /// Text typed in the capture field and not yet submitted.
    fn capture_draft(&self) -> Result<String>;
    fn set_capture_draft(&mut self, text: &str) -> Result<()>;
}
