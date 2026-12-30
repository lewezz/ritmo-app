use std::path::Path;

use chrono::{Duration, NaiveDate};
use chrono_tz::Tz;
use ritmo_core::{
    CalendarEvent, Capacity, CapturedText, DailyPlan, DomainError, Estimate, EventDraft, EventId,
    FocusId, FocusSession, InboxItem, InboxItemId, LocalDay, Note, NoteDraft, NoteId, PlanItem,
    PlanItemState, PlanMode, PlanningInput, PlanningProposal, Project, ProjectDraft, ProjectId,
    ProjectState, Record, Revision, Routine, RoutineDraft, RoutineId, RoutineMark, RoutineRecord,
    Task, TaskDraft, TaskId, TaskState, Timestamp, WorkHours, is_available, propose,
};

use crate::{AnyRecord, AppError, Clock, PlanChange, Records, Repository, RepositoryError};

/// Available time assumed until the user says otherwise. Product hypothesis.
const DEFAULT_CAPACITY_MINUTES: u32 = 120;
/// Dates without use after which coming back is made easier. Product hypothesis.
const RETURN_AFTER_DAYS: i64 = 3;
/// How far back the snapshot remembers what was said about routines.
const RECORD_DAYS: i64 = 7;

/// What the last undoable action was, so the UI can name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoKind {
    Capture,
    Convert,
    ConvertToEvent,
    ConvertToNote,
    CreateTask,
    CreateEvent,
    CreateNote,
    CreateProject,
    CreateRoutine,
    MarkRoutine,
    /// Of any kind of record.
    Edit,
    CompleteProject,
    ReopenProject,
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
    pub notes: Vec<Note>,
    pub projects: Vec<Project>,
    pub routines: Vec<Routine>,
    /// Of the last seven dates, today included.
    pub records: Vec<RoutineRecord>,
    pub today: Today,
    /// The one that is not finished, running or not.
    pub focus: Option<FocusSession>,
    pub last_review: Option<NaiveDate>,
    pub undo: Option<UndoKind>,
}

#[derive(Debug)]
enum Reversal {
    /// Created by the action: undoing archives it, so that no text is lost.
    ArchiveItem(InboxItemId),
    ArchiveTask(TaskId),
    ArchiveRecord(AnyRecord),
    RestoreItem(InboxItem),
    /// The second one restores the plan if the action changed it.
    RestoreTask(Task, Option<PlanChange>),
    RestorePlan(PlanChange),
    RestoreRecord(AnyRecord),
    /// Puts back what was said, if it still says `expected`.
    RestoreMark {
        routine: RoutineId,
        date: NaiveDate,
        expected: Option<RoutineMark>,
        before: Option<RoutineRecord>,
    },
    RevertConversion {
        item: InboxItem,
        task: TaskId,
    },
    RevertToItem {
        item: InboxItem,
        record: AnyRecord,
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
    /// Date of the last automatic backup made or tried.
    backed_up: Option<NaiveDate>,
}

impl<R: Repository, C: Clock> Ritmo<R, C> {
    pub fn new(repository: R, clock: C) -> Self {
        Self {
            repository,
            clock,
            undo: Vec::new(),
            backed_up: None,
        }
    }

    pub fn snapshot(&self) -> Result<Snapshot, AppError> {
        let now = self.clock.now();
        let tasks = self.repository.tasks()?;
        let events = self.repository.all()?;
        let projects = self.repository.all()?;
        let since = self.local_date() - Duration::days(RECORD_DAYS - 1);
        Ok(Snapshot {
            now,
            inbox: self.repository.inbox_items()?,
            today: self.today(now, &tasks, &events, &projects)?,
            tasks,
            events,
            notes: self.repository.all()?,
            projects,
            routines: self.repository.all()?,
            records: self.repository.routine_records(since)?,
            focus: self.repository.open_session()?,
            last_review: self.repository.last_review()?,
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
        let event = CalendarEvent::create(EventId::random(), draft, self.clock.now());
        let id_of_event = event.id;
        self.convert_to_record(UndoKind::ConvertToEvent, id, event, |item, now| {
            item.convert_to_event(id_of_event, now)
        })?;
        Ok(id_of_event)
    }

    /// A note only needs its text, so the captured one is enough.
    pub fn convert_to_note(&mut self, id: InboxItemId) -> Result<NoteId, AppError> {
        let draft = NoteDraft {
            title: None,
            body: self.item(id)?.text,
            project: None,
        };
        let note = Note::create(NoteId::random(), draft, self.clock.now());
        let id_of_note = note.id;
        self.convert_to_record(UndoKind::ConvertToNote, id, note, |item, now| {
            item.convert_to_note(id_of_note, now)
        })?;
        Ok(id_of_note)
    }

    fn convert_to_record(
        &mut self,
        kind: UndoKind,
        id: InboxItemId,
        record: impl Into<AnyRecord>,
        convert: impl FnOnce(&InboxItem, Timestamp) -> Result<InboxItem, DomainError>,
    ) -> Result<(), AppError> {
        let before = self.item(id)?;
        let after = convert(&before, self.clock.now())?;
        let record = record.into();
        self.repository
            .convert_to_record(&after, before.revision, &record)?;
        let reversal = Reversal::RevertToItem {
            item: before,
            record,
        };
        self.push(kind, after.revision, reversal);
        Ok(())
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
        self.change_task(UndoKind::Edit, id, |task, now| {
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
        self.create(UndoKind::CreateEvent, EventId::random(), draft)
    }

    pub fn create_note(&mut self, draft: NoteDraft) -> Result<NoteId, AppError> {
        self.create(UndoKind::CreateNote, NoteId::random(), draft)
    }

    pub fn create_project(&mut self, draft: ProjectDraft) -> Result<ProjectId, AppError> {
        self.create(UndoKind::CreateProject, ProjectId::random(), draft)
    }

    pub fn create_routine(&mut self, draft: RoutineDraft) -> Result<RoutineId, AppError> {
        self.create(UndoKind::CreateRoutine, RoutineId::random(), draft)
    }

    /// Starts to work on something, for as long as the user wants.
    pub fn start_focus(
        &mut self,
        task: Option<TaskId>,
        planned: Option<Estimate>,
    ) -> Result<FocusId, AppError> {
        if self.repository.open_session()?.is_some() {
            return Err(DomainError::SessionOpen.into());
        }
        if let Some(id) = task {
            let task = self.repository.task(id)?.ok_or(AppError::NotFound)?;
            if task.state != TaskState::Open {
                return Err(DomainError::InvalidTransition.into());
            }
        }
        let session = FocusSession::start(FocusId::random(), task, planned, self.clock.now());
        self.repository.insert_session(&session)?;
        Ok(session.id)
    }

    pub fn pause_focus(&mut self) -> Result<(), AppError> {
        self.change_focus(FocusSession::pause)
    }

    pub fn resume_focus(&mut self) -> Result<(), AppError> {
        self.change_focus(FocusSession::resume)
    }

    /// Ends the session. Its task stays as it is.
    pub fn finish_focus(&mut self) -> Result<(), AppError> {
        self.change_focus(FocusSession::finish)
    }

    /// Counts the time of the running session and makes the backup of the day.
    /// To be called on opening and every minute.
    pub fn tick(&mut self) -> Result<(), AppError> {
        self.update_running(|session, now| session.beat(now))?;
        let today = self.local_date();
        if self.backed_up == Some(today) {
            return Ok(());
        }
        // Also if it fails: once a day is enough to say so.
        self.backed_up = Some(today);
        self.repository
            .backup_of_day(today)
            .map_err(AppError::DailyBackup)
    }

    /// The app has just opened: if a session was running, nobody knows what
    /// happened since, so the user decides whether to go on.
    pub fn recover(&mut self) -> Result<(), AppError> {
        self.update_running(|session, _| session.interrupt())
    }

    fn update_running(
        &mut self,
        change: impl FnOnce(&FocusSession, Timestamp) -> FocusSession,
    ) -> Result<(), AppError> {
        let session = self.repository.open_session()?;
        if let Some(session) = session.filter(FocusSession::is_running) {
            let after = change(&session, self.clock.now());
            self.repository.update_session(&after, session.revision)?;
        }
        Ok(())
    }

    fn change_focus(
        &mut self,
        change: impl FnOnce(&FocusSession, Timestamp) -> Result<FocusSession, DomainError>,
    ) -> Result<(), AppError> {
        let session = self.repository.open_session()?.ok_or(AppError::NotFound)?;
        let after = change(&session, self.clock.now())?;
        Ok(self.repository.update_session(&after, session.revision)?)
    }

    /// Notes that the weekly review was made today. Nothing depends on it.
    pub fn finish_review(&mut self) -> Result<(), AppError> {
        let today = self.local_date();
        Ok(self.repository.set_last_review(today)?)
    }

    /// Notes whether a routine was done on a date, or with `None` forgets it.
    /// It has no other consequence: nothing is owed for a skipped one.
    pub fn mark_routine(
        &mut self,
        id: RoutineId,
        date: NaiveDate,
        mark: Option<RoutineMark>,
    ) -> Result<(), AppError> {
        let routine: Routine = self.repository.get(id)?.ok_or(AppError::NotFound)?;
        let records = self.repository.routine_records(date)?;
        let before = records
            .into_iter()
            .find(|record| record.routine == id && record.date == date);
        let expected = before.map(|record| record.mark);
        if routine.archived || date > self.local_date() || expected == mark {
            return Err(DomainError::InvalidTransition.into());
        }
        let new = mark.map(|mark| RoutineRecord {
            routine: id,
            date,
            mark,
            recorded_at: self.clock.now(),
        });
        self.repository
            .change_routine_record(id, date, expected, new.as_ref())?;
        let reversal = Reversal::RestoreMark {
            routine: id,
            date,
            expected: mark,
            before,
        };
        self.push(UndoKind::MarkRoutine, 0, reversal);
        Ok(())
    }

    /// Completes or reopens a project. Its tasks stay as they are.
    pub fn set_project_state(
        &mut self,
        id: ProjectId,
        state: ProjectState,
    ) -> Result<(), AppError> {
        let kind = match state {
            ProjectState::Completed => UndoKind::CompleteProject,
            ProjectState::Active | ProjectState::OnHold => UndoKind::ReopenProject,
        };
        self.change(kind, id, |project: &Project, now| {
            let content = ProjectDraft {
                state,
                ..project.content.clone()
            };
            Ok(project.edit(content, now)?)
        })
    }

    /// `expected` is the revision shown in the editor, as in [`Ritmo::edit_task`].
    pub fn edit<I, D>(&mut self, id: I, expected: Revision, draft: D) -> Result<(), AppError>
    where
        R: Records<I, D>,
        I: Copy,
        D: Clone,
        AnyRecord: From<Record<I, D>>,
    {
        self.change(UndoKind::Edit, id, |record: &Record<I, D>, now| {
            if record.revision != expected {
                return Err(RepositoryError::Conflict.into());
            }
            Ok(record.edit(draft, now)?)
        })
    }

    /// Takes one date out of an appointment that repeats.
    pub fn skip_event_date(&mut self, id: EventId, date: NaiveDate) -> Result<(), AppError> {
        let event: CalendarEvent = self.repository.get(id)?.ok_or(AppError::NotFound)?;
        let mut draft = event.content;
        let repeat = draft.repeat.as_mut();
        let repeat = repeat.filter(|repeat| !repeat.skipped.contains(&date));
        let repeat = repeat.ok_or(DomainError::InvalidTransition)?;
        repeat.skipped.push(date);
        repeat.skipped.sort();
        self.edit(id, event.revision, draft)
    }

    pub fn archive<I, D>(&mut self, id: I) -> Result<(), AppError>
    where
        R: Records<I, D>,
        I: Copy,
        D: Clone,
        AnyRecord: From<Record<I, D>>,
    {
        self.change(UndoKind::Archive, id, |r: &Record<I, D>, now| {
            Ok(r.archive(now)?)
        })
    }

    pub fn unarchive<I, D>(&mut self, id: I) -> Result<(), AppError>
    where
        R: Records<I, D>,
        I: Copy,
        D: Clone,
        AnyRecord: From<Record<I, D>>,
    {
        self.change(UndoKind::Unarchive, id, |r: &Record<I, D>, now| {
            Ok(r.unarchive(now)?)
        })
    }

    fn create<I, D>(&mut self, kind: UndoKind, id: I, draft: D) -> Result<I, AppError>
    where
        R: Records<I, D>,
        I: Copy,
        D: Clone,
        AnyRecord: From<Record<I, D>>,
    {
        let record = Record::create(id, draft, self.clock.now());
        self.repository.insert(&record)?;
        let revision = record.revision;
        self.push(kind, revision, Reversal::ArchiveRecord(record.into()));
        Ok(id)
    }

    fn change<I, D>(
        &mut self,
        kind: UndoKind,
        id: I,
        change: impl FnOnce(&Record<I, D>, Timestamp) -> Result<Record<I, D>, AppError>,
    ) -> Result<(), AppError>
    where
        R: Records<I, D>,
        I: Copy,
        AnyRecord: From<Record<I, D>>,
    {
        let before = self.repository.get(id)?.ok_or(AppError::NotFound)?;
        let after = change(&before, self.clock.now())?;
        self.repository.update(&after, before.revision)?;
        let revision = after.revision;
        self.push(kind, revision, Reversal::RestoreRecord(before.into()));
        Ok(())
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
        let events: Vec<CalendarEvent> = self.repository.all()?;
        let on_hold = on_hold(&self.repository.all()?);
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
                on_hold: &on_hold,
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

    pub fn export(&self, path: &Path) -> Result<(), AppError> {
        Ok(self.repository.export(path, self.clock.now())?)
    }

    pub fn backup(&self, path: &Path) -> Result<(), AppError> {
        Ok(self.repository.backup(path)?)
    }

    /// Replaces everything with a backup. The text being written stays, and
    /// what was done before can no longer be undone: it was on other data.
    pub fn restore(&mut self, source: &Path) -> Result<(), AppError> {
        let draft = self.repository.capture_draft()?;
        self.repository.restore(source, self.clock.now())?;
        self.undo.clear();
        self.repository.set_capture_draft(&draft)?;
        self.recover()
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
            Reversal::ArchiveRecord(record) => match record {
                AnyRecord::Event(r) => repository.update(&r.archive(now)?, revision)?,
                AnyRecord::Note(r) => repository.update(&r.archive(now)?, revision)?,
                AnyRecord::Project(r) => repository.update(&r.archive(now)?, revision)?,
                AnyRecord::Routine(r) => repository.update(&r.archive(now)?, revision)?,
            },
            Reversal::RestoreRecord(before) => match before {
                AnyRecord::Event(r) => repository.update(r, revision)?,
                AnyRecord::Note(r) => repository.update(r, revision)?,
                AnyRecord::Project(r) => repository.update(r, revision)?,
                AnyRecord::Routine(r) => repository.update(r, revision)?,
            },
            Reversal::RestoreMark {
                routine,
                date,
                expected,
                before,
            } => {
                let before = before.as_ref();
                repository.change_routine_record(*routine, *date, *expected, before)?;
            }
            Reversal::RevertToItem { item, record } => {
                repository.revert_to_item(item, revision, record)?;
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
        projects: &[Project],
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
            on_hold: &on_hold(projects),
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

fn on_hold(projects: &[Project]) -> Vec<ProjectId> {
    let paused = |project: &&Project| project.content.state == ProjectState::OnHold;
    projects.iter().filter(paused).map(|p| p.id).collect()
}
