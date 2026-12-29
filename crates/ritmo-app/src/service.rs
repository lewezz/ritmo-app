use chrono::NaiveDate;
use chrono_tz::Tz;
use ritmo_core::{
    CalendarEvent, Capacity, CapturedText, DailyPlan, DomainError, EventDraft, EventId, InboxItem,
    InboxItemId, LocalDay, PlanItem, PlanItemState, PlanMode, PlanningInput, PlanningProposal,
    Revision, Task, TaskDraft, TaskId, TaskState, Timestamp, WorkHours, is_available, propose,
};

use crate::{AppError, Clock, PlanChange, Repository, RepositoryError};

/// Available time assumed until the user says otherwise. Product hypothesis.
const DEFAULT_CAPACITY_MINUTES: u32 = 120;
/// Dates without use after which coming back is made easier. Product hypothesis.
const RETURN_AFTER_DAYS: i64 = 3;

/// What the last undoable action was, so the UI can name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoKind {
    Capture,
    Convert,
    ConvertToEvent,
    CreateTask,
    CreateEvent,
    EditTask,
    EditEvent,
    CompleteTask,
    ReopenTask,
    Archive,
    Unarchive,
    Postpone,
    ChangePlan,
}

/// The current date: what was decided and what the planner says about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Today {
    pub date: NaiveDate,
    pub timezone: Tz,
    /// Of the plan if there is one; otherwise, those used for the proposal.
    pub capacity: Capacity,
    pub mode: PlanMode,
    pub hours: Option<WorkHours>,
    /// What the user accepted. `None` until they do.
    pub plan: Option<DailyPlan>,
    /// Suggestions if there is no plan; otherwise, the assessment of the plan.
    pub proposal: PlanningProposal,
    /// The user comes back after several dates without using the app.
    pub returning: bool,
}

/// Everything the UI needs to draw itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub now: Timestamp,
    pub inbox: Vec<InboxItem>,
    pub tasks: Vec<Task>,
    /// Archived ones included.
    pub events: Vec<CalendarEvent>,
    pub today: Today,
    pub undo: Option<UndoKind>,
}

#[derive(Debug)]
enum Reversal {
    /// Created by the action: undoing archives it, so that no text is lost.
    ArchiveItem(InboxItemId),
    ArchiveTask(TaskId),
    ArchiveEvent(EventId),
    RestoreItem(InboxItem),
    /// The second one restores the plan if the action changed it.
    RestoreTask(Task, Option<PlanChange>),
    RestorePlan(PlanChange),
    RestoreEvent(CalendarEvent),
    RevertConversion {
        item: InboxItem,
        task: TaskId,
    },
    RevertEventConversion {
        item: InboxItem,
        event: EventId,
    },
}

#[derive(Debug)]
struct UndoEntry {
    kind: UndoKind,
    /// Revision left by the action. If the record moved on, undoing is refused.
    /// Plans carry theirs in the reversal.
    revision: Revision,
    reversal: Reversal,
}

/// Application service. Owns the storage and the in-memory undo history.
pub struct Ritmo<R, C> {
    repository: R,
    clock: C,
    undo: Vec<UndoEntry>,
}

impl<R: Repository, C: Clock> Ritmo<R, C> {
    pub fn new(repository: R, clock: C) -> Self {
        Self {
            repository,
            clock,
            undo: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> Result<Snapshot, AppError> {
        let now = self.clock.now();
        let tasks = self.repository.tasks()?;
        let events = self.repository.events()?;
        Ok(Snapshot {
            now,
            inbox: self.repository.inbox_items()?,
            today: self.today(now, &tasks, &events)?,
            tasks,
            events,
            undo: self.undo.last().map(|entry| entry.kind),
        })
    }

    /// Saves the text in the inbox. The draft it came from is cleared separately.
    pub fn capture(&mut self, text: &str) -> Result<InboxItemId, AppError> {
        let text = CapturedText::new(text)?;
        let item = InboxItem::capture(InboxItemId::random(), text, self.clock.now());
        self.repository.insert_inbox_item(&item)?;
        self.push(
            UndoKind::Capture,
            item.revision,
            Reversal::ArchiveItem(item.id),
        );
        Ok(item.id)
    }

    pub fn convert_to_task(
        &mut self,
        id: InboxItemId,
        draft: TaskDraft,
    ) -> Result<TaskId, AppError> {
        let now = self.clock.now();
        let before = self.item(id)?;
        let task = Task::create(TaskId::random(), draft, now);
        let after = before.convert_to_task(task.id, now)?;
        self.repository.convert(&after, before.revision, &task)?;
        self.push(
            UndoKind::Convert,
            after.revision,
            Reversal::RevertConversion {
                item: before,
                task: task.id,
            },
        );
        Ok(task.id)
    }

    pub fn convert_to_event(
        &mut self,
        id: InboxItemId,
        draft: EventDraft,
    ) -> Result<EventId, AppError> {
        let now = self.clock.now();
        let before = self.item(id)?;
        let event = CalendarEvent::create(EventId::random(), draft, now);
        let after = before.convert_to_event(event.id, now)?;
        self.repository
            .convert_to_event(&after, before.revision, &event)?;
        self.push(
            UndoKind::ConvertToEvent,
            after.revision,
            Reversal::RevertEventConversion {
                item: before,
                event: event.id,
            },
        );
        Ok(event.id)
    }

    pub fn archive_item(&mut self, id: InboxItemId) -> Result<(), AppError> {
        self.change_item(UndoKind::Archive, id, InboxItem::archive)
    }

    pub fn unarchive_item(&mut self, id: InboxItemId) -> Result<(), AppError> {
        self.change_item(UndoKind::Unarchive, id, InboxItem::unarchive)
    }

    pub fn create_task(&mut self, draft: TaskDraft) -> Result<TaskId, AppError> {
        let task = Task::create(TaskId::random(), draft, self.clock.now());
        self.repository.insert_task(&task)?;
        self.push(
            UndoKind::CreateTask,
            task.revision,
            Reversal::ArchiveTask(task.id),
        );
        Ok(task.id)
    }

    /// `expected` is the revision shown in the editor, so a stale form cannot
    /// overwrite a newer version.
    pub fn edit_task(
        &mut self,
        id: TaskId,
        expected: Revision,
        draft: TaskDraft,
    ) -> Result<(), AppError> {
        self.change_task(UndoKind::EditTask, id, |task, now| {
            if task.revision != expected {
                return Err(RepositoryError::Conflict.into());
            }
            Ok(task.edit(draft, now)?)
        })
    }

    /// Hides the task from the proposals until `day`. The deadline stays.
    pub fn postpone_task(&mut self, id: TaskId, day: LocalDay) -> Result<(), AppError> {
        self.change_task(UndoKind::Postpone, id, |task, now| {
            let draft = TaskDraft {
                not_before: Some(day),
                ..task.content.clone()
            };
            Ok(task.edit(draft, now)?)
        })
    }

    /// Adds an appointment or a time block. Overlapping others is allowed.
    pub fn create_event(&mut self, draft: EventDraft) -> Result<EventId, AppError> {
        let event = CalendarEvent::create(EventId::random(), draft, self.clock.now());
        self.repository.insert_event(&event)?;
        self.push(
            UndoKind::CreateEvent,
            event.revision,
            Reversal::ArchiveEvent(event.id),
        );
        Ok(event.id)
    }

    /// `expected` is the revision shown in the editor, as in [`Ritmo::edit_task`].
    pub fn edit_event(
        &mut self,
        id: EventId,
        expected: Revision,
        draft: EventDraft,
    ) -> Result<(), AppError> {
        self.change_event(UndoKind::EditEvent, id, |event, now| {
            if event.revision != expected {
                return Err(RepositoryError::Conflict.into());
            }
            Ok(event.edit(draft, now)?)
        })
    }

    pub fn archive_event(&mut self, id: EventId) -> Result<(), AppError> {
        self.change_event(UndoKind::Archive, id, |e, now| Ok(e.archive(now)?))
    }

    pub fn unarchive_event(&mut self, id: EventId) -> Result<(), AppError> {
        self.change_event(UndoKind::Unarchive, id, |e, now| Ok(e.unarchive(now)?))
    }

    /// Makes the plan of today from a new proposal. What the user chose or
    /// moved is kept, and what they removed is not suggested again.
    pub fn plan_today(
        &mut self,
        capacity: Capacity,
        mode: PlanMode,
        hours: Option<WorkHours>,
    ) -> Result<(), AppError> {
        let now = self.clock.now();
        let tasks = self.repository.tasks()?;
        let events = self.repository.events()?;
        self.change_plan(|plan| {
            let kept: Vec<TaskId> = plan
                .items
                .iter()
                .filter(|item| item.manual && item.state == PlanItemState::Selected)
                .map(|item| item.task)
                .collect();
            let excluded: Vec<TaskId> = plan.in_state(PlanItemState::Removed).collect();
            let proposal = propose(&PlanningInput {
                now,
                timezone: plan.timezone,
                capacity,
                mode,
                hours,
                tasks: &tasks,
                events: &events,
                kept: &kept,
                excluded: &excluded,
                suggest: true,
            });
            plan.items
                .retain(|item| item.state != PlanItemState::Selected);
            for suggestion in proposal.suggestions {
                // A task reopened after being completed in this same plan.
                plan.items.retain(|item| item.task != suggestion.task);
                plan.items.push(PlanItem {
                    task: suggestion.task,
                    state: PlanItemState::Selected,
                    manual: kept.contains(&suggestion.task),
                });
            }
            plan.capacity = capacity;
            plan.mode = mode;
            plan.hours = hours;
            Ok(())
        })
    }

    pub fn add_to_today(&mut self, id: TaskId) -> Result<(), AppError> {
        let task = self.repository.task(id)?.ok_or(AppError::NotFound)?;
        if task.state != TaskState::Open {
            return Err(DomainError::InvalidTransition.into());
        }
        self.change_plan(|plan| plan.add(id))
    }

    pub fn remove_from_today(&mut self, id: TaskId) -> Result<(), AppError> {
        self.change_plan(|plan| {
            plan.mark(id, PlanItemState::Removed)
                .then_some(())
                .ok_or(DomainError::InvalidTransition)
        })
    }

    pub fn move_up_today(&mut self, id: TaskId) -> Result<(), AppError> {
        self.change_plan(|plan| {
            plan.move_up(id)
                .then_some(())
                .ok_or(DomainError::InvalidTransition)
        })
    }

    pub fn complete_task(&mut self, id: TaskId) -> Result<(), AppError> {
        self.change_task(UndoKind::CompleteTask, id, |t, now| Ok(t.complete(now)?))
    }

    pub fn reopen_task(&mut self, id: TaskId) -> Result<(), AppError> {
        self.change_task(UndoKind::ReopenTask, id, |t, now| Ok(t.reopen(now)?))
    }

    pub fn archive_task(&mut self, id: TaskId) -> Result<(), AppError> {
        self.change_task(UndoKind::Archive, id, |t, now| Ok(t.archive(now)?))
    }

    pub fn unarchive_task(&mut self, id: TaskId) -> Result<(), AppError> {
        self.change_task(UndoKind::Unarchive, id, |t, now| Ok(t.unarchive(now)?))
    }

    /// Reverts the last action of this session.
    ///
    /// Restored records recover their previous revision, so older entries of the
    /// history stay valid. On a conflict the entry is dropped (it can never
    /// succeed again); on any other failure it is kept and can be retried.
    pub fn undo(&mut self) -> Result<UndoKind, AppError> {
        let entry = self.undo.last().ok_or(AppError::NothingToUndo)?;
        let kind = entry.kind;
        let result = Self::revert(&mut self.repository, self.clock.now(), entry);
        let retryable = matches!(
            result,
            Err(AppError::Repository(
                RepositoryError::Storage(_)
                    | RepositoryError::Corrupt(_)
                    | RepositoryError::NewerSchema { .. }
            ))
        );
        if !retryable {
            self.undo.pop();
        }
        result.map(|()| kind)
    }

    pub fn capture_draft(&self) -> Result<String, AppError> {
        Ok(self.repository.capture_draft()?)
    }

    pub fn save_capture_draft(&mut self, text: &str) -> Result<(), AppError> {
        Ok(self.repository.set_capture_draft(text)?)
    }

    fn revert(repository: &mut R, now: Timestamp, entry: &UndoEntry) -> Result<(), AppError> {
        let revision = entry.revision;
        match &entry.reversal {
            Reversal::ArchiveItem(id) => {
                let item = repository.inbox_item(*id)?.ok_or(AppError::NotFound)?;
                repository.update_inbox_item(&item.archive(now)?, revision)?;
            }
            Reversal::ArchiveTask(id) => {
                let task = repository.task(*id)?.ok_or(AppError::NotFound)?;
                repository.update_task(&task.archive(now)?, revision, None)?;
            }
            Reversal::RestoreItem(before) => repository.update_inbox_item(before, revision)?,
            Reversal::RestoreTask(before, plan) => {
                repository.update_task(before, revision, plan.as_ref())?;
            }
            Reversal::ArchiveEvent(id) => {
                let event = repository.event(*id)?.ok_or(AppError::NotFound)?;
                repository.update_event(&event.archive(now)?, revision)?;
            }
            Reversal::RestoreEvent(before) => repository.update_event(before, revision)?,
            Reversal::RevertEventConversion { item, event } => {
                repository.revert_event_conversion(item, revision, *event, 1)?;
            }
            Reversal::RestorePlan(change) => repository.change_plan(change)?,
            Reversal::RevertConversion { item, task } => {
                // A task is always created at revision 1: any other means later edits.
                repository.revert_conversion(item, revision, *task, 1)?;
            }
        }
        Ok(())
    }

    fn change_item(
        &mut self,
        kind: UndoKind,
        id: InboxItemId,
        change: impl FnOnce(&InboxItem, Timestamp) -> Result<InboxItem, DomainError>,
    ) -> Result<(), AppError> {
        let before = self.item(id)?;
        let after = change(&before, self.clock.now())?;
        self.repository.update_inbox_item(&after, before.revision)?;
        self.push(kind, after.revision, Reversal::RestoreItem(before));
        Ok(())
    }

    fn change_event(
        &mut self,
        kind: UndoKind,
        id: EventId,
        change: impl FnOnce(&CalendarEvent, Timestamp) -> Result<CalendarEvent, AppError>,
    ) -> Result<(), AppError> {
        let before = self.repository.event(id)?.ok_or(AppError::NotFound)?;
        let after = change(&before, self.clock.now())?;
        self.repository.update_event(&after, before.revision)?;
        self.push(kind, after.revision, Reversal::RestoreEvent(before));
        Ok(())
    }

    fn change_task(
        &mut self,
        kind: UndoKind,
        id: TaskId,
        change: impl FnOnce(&Task, Timestamp) -> Result<Task, AppError>,
    ) -> Result<(), AppError> {
        let before = self.repository.task(id)?.ok_or(AppError::NotFound)?;
        let after = change(&before, self.clock.now())?;
        let plan = self.plan_after(&after)?;
        self.repository
            .update_task(&after, before.revision, plan.as_ref().map(|(new, _)| new))?;
        let restore = plan.map(|(_, old)| old);
        self.push(kind, after.revision, Reversal::RestoreTask(before, restore));
        Ok(())
    }

    /// If the changed task is a priority of today and can no longer be worked
    /// on, how the plan must change with it, and how to undo that.
    fn plan_after(&self, task: &Task) -> Result<Option<(PlanChange, PlanChange)>, AppError> {
        let today = self.local_date();
        let state = match task.state {
            TaskState::Completed { .. } => PlanItemState::Done,
            _ if is_available(task, today) => return Ok(None),
            _ => PlanItemState::Removed,
        };
        let Some(before) = self.repository.plan(today)? else {
            return Ok(None);
        };
        let mut after = before.clone();
        if !after.mark(task.id, state) {
            return Ok(None);
        }
        Ok(Some(self.plan_changes(Some(before), after)))
    }

    /// Applies `change` to the plan of today, or to an empty one.
    fn change_plan(
        &mut self,
        change: impl FnOnce(&mut DailyPlan) -> Result<(), DomainError>,
    ) -> Result<(), AppError> {
        let date = self.local_date();
        let before = self.repository.plan(date)?;
        let mut after = match &before {
            Some(plan) => plan.clone(),
            None => {
                let (capacity, hours) = self.usual_settings()?;
                DailyPlan {
                    date,
                    timezone: self.clock.timezone(),
                    mode: PlanMode::default(),
                    capacity,
                    hours,
                    items: Vec::new(),
                    updated_at: self.clock.now(),
                    revision: 0,
                }
            }
        };
        change(&mut after)?;
        let (new, old) = self.plan_changes(before, after);
        self.repository.change_plan(&new)?;
        self.push(UndoKind::ChangePlan, 0, Reversal::RestorePlan(old));
        Ok(())
    }

    /// The change from `before` to `after`, and the opposite one.
    fn plan_changes(
        &self,
        before: Option<DailyPlan>,
        mut after: DailyPlan,
    ) -> (PlanChange, PlanChange) {
        after.timezone = self.clock.timezone();
        after.updated_at = self.clock.now();
        after.revision += 1;
        let date = after.date;
        let undo = PlanChange {
            date,
            expected: Some(after.revision),
            plan: before.clone(),
        };
        let change = PlanChange {
            date,
            expected: before.map(|plan| plan.revision),
            plan: Some(after),
        };
        (change, undo)
    }

    fn today(
        &self,
        now: Timestamp,
        tasks: &[Task],
        events: &[CalendarEvent],
    ) -> Result<Today, AppError> {
        let timezone = self.clock.timezone();
        let date = now.with_timezone(&timezone).date_naive();
        let plan = self.repository.plan(date)?;
        let (mode, (capacity, hours)) = match &plan {
            Some(plan) => (plan.mode, (plan.capacity, plan.hours)),
            None => (PlanMode::default(), self.usual_settings()?),
        };
        let kept: Vec<TaskId> = plan.iter().flat_map(DailyPlan::selected).collect();
        let proposal = propose(&PlanningInput {
            now,
            timezone,
            capacity,
            mode,
            hours,
            tasks,
            events,
            kept: &kept,
            excluded: &[],
            suggest: plan.is_none(),
        });
        let returning = self
            .repository
            .last_use()?
            .is_some_and(|last| (date - last).num_days() >= RETURN_AFTER_DAYS);
        Ok(Today {
            date,
            timezone,
            capacity,
            mode,
            hours,
            plan,
            proposal,
            returning,
        })
    }

    /// Those of the last plan. Nobody's work hours are assumed.
    fn usual_settings(&self) -> Result<(Capacity, Option<WorkHours>), AppError> {
        match self.repository.last_settings()? {
            Some(settings) => Ok(settings),
            None => Ok((Capacity::from_minutes(DEFAULT_CAPACITY_MINUTES)?, None)),
        }
    }

    fn local_date(&self) -> NaiveDate {
        let now = self.clock.now();
        now.with_timezone(&self.clock.timezone()).date_naive()
    }

    fn item(&self, id: InboxItemId) -> Result<InboxItem, AppError> {
        self.repository.inbox_item(id)?.ok_or(AppError::NotFound)
    }

    /// Called after every committed action.
    fn push(&mut self, kind: UndoKind, revision: Revision, reversal: Reversal) {
        let today = self.local_date();
        // The action is already saved: failing to note the date must not
        // report it as failed. It only affects when the return help appears.
        if !matches!(self.repository.last_use(), Ok(Some(last)) if last == today) {
            let _ = self.repository.set_last_use(today);
        }
        self.undo.push(UndoEntry {
            kind,
            revision,
            reversal,
        });
    }
}
