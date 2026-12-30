use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use chrono::NaiveDate;
use ritmo_core::{
    Capacity, Estimate, EventDraft, EventId, InboxItemId, LocalDay, NoteDraft, NoteId, PlanMode,
    ProjectDraft, ProjectId, ProjectState, Revision, RoutineDraft, RoutineId, RoutineMark,
    TaskDraft, TaskId, WorkHours,
};
use thiserror::Error;

use crate::{AppError, Clock, Repository, Ritmo, Snapshot};

/// Identifier of a record of any kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordId {
    Event(EventId),
    Note(NoteId),
    Project(ProjectId),
    Routine(RoutineId),
}

/// Requests the UI can make. One command produces exactly one [`Event::Finished`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Looks at the clock again.
    Refresh,
    StartFocus(Option<TaskId>, Option<Estimate>),
    PauseFocus,
    ResumeFocus,
    FinishFocus,
    FinishReview,
    Capture(String),
    SaveDraft(String),
    Convert(InboxItemId, TaskDraft),
    ConvertToEvent(InboxItemId, EventDraft),
    ConvertToNote(InboxItemId),
    ArchiveItem(InboxItemId),
    UnarchiveItem(InboxItemId),
    CreateTask(TaskDraft),
    EditTask(TaskId, Revision, TaskDraft),
    CompleteTask(TaskId),
    ReopenTask(TaskId),
    ArchiveTask(TaskId),
    UnarchiveTask(TaskId),
    PostponeTask(TaskId, LocalDay),
    CreateEvent(EventDraft),
    EditEvent(EventId, Revision, EventDraft),
    SkipEventDate(EventId, NaiveDate),
    CreateNote(NoteDraft),
    EditNote(NoteId, Revision, NoteDraft),
    CreateProject(ProjectDraft),
    EditProject(ProjectId, Revision, ProjectDraft),
    SetProjectState(ProjectId, ProjectState),
    CreateRoutine(RoutineDraft),
    EditRoutine(RoutineId, Revision, RoutineDraft),
    MarkRoutine(RoutineId, NaiveDate, Option<RoutineMark>),
    ArchiveRecord(RecordId),
    UnarchiveRecord(RecordId),
    PlanToday(Capacity, PlanMode, Option<WorkHours>),
    AddToToday(TaskId),
    RemoveFromToday(TaskId),
    MoveUpToday(TaskId),
    Undo,
    Export(PathBuf),
    Backup(PathBuf),
    Restore(PathBuf),
}

#[derive(Debug)]
pub enum Event {
    /// Storage is ready. Carries the draft left in the capture field last time.
    Opened { draft: String, snapshot: Snapshot },
    /// Storage could not be opened. The worker has stopped; nothing was changed.
    OpenFailed(AppError),
    /// `result` is `Ok` only once the change is committed.
    Finished {
        command: Command,
        result: Result<(), AppError>,
        /// State after the command, or why it could not be read.
        snapshot: Result<Snapshot, AppError>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the storage worker is not running")]
pub struct WorkerStopped;

/// Serial thread that owns the storage connection, so the UI thread never does I/O.
pub struct Worker {
    commands: Option<Sender<Command>>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// `open` runs on the worker thread. `notify` is called there too, once per
    /// event: a UI must hop to its own thread inside it.
    pub fn spawn<R, C, O, N>(open: O, clock: C, notify: N) -> std::io::Result<Self>
    where
        R: Repository,
        C: Clock + Send + 'static,
        O: FnOnce() -> Result<R, AppError> + Send + 'static,
        N: Fn(Event) + Send + 'static,
    {
        let (commands, inbox) = mpsc::channel::<Command>();
        let thread = thread::Builder::new()
            .name("ritmo-storage".into())
            .spawn(move || {
                let opened = open().and_then(|repository| {
                    let mut ritmo = Ritmo::new(repository, clock);
                    ritmo.recover()?;
                    let draft = ritmo.capture_draft()?;
                    let snapshot = ritmo.snapshot()?;
                    Ok((ritmo, draft, snapshot))
                });
                let mut ritmo = match opened {
                    Ok((ritmo, draft, snapshot)) => {
                        notify(Event::Opened { draft, snapshot });
                        ritmo
                    }
                    Err(error) => return notify(Event::OpenFailed(error)),
                };
                for command in inbox {
                    let result = run(&mut ritmo, command.clone());
                    let snapshot = ritmo.snapshot();
                    notify(Event::Finished {
                        command,
                        result,
                        snapshot,
                    });
                }
            })?;
        Ok(Self {
            commands: Some(commands),
            thread: Some(thread),
        })
    }

    pub fn send(&self, command: Command) -> Result<(), WorkerStopped> {
        self.commands
            .as_ref()
            .ok_or(WorkerStopped)?
            .send(command)
            .map_err(|_| WorkerStopped)
    }
}

impl Drop for Worker {
    /// Finishes the queued commands and closes the storage.
    fn drop(&mut self) {
        self.commands.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run<R: Repository, C: Clock>(ritmo: &mut Ritmo<R, C>, command: Command) -> Result<(), AppError> {
    match command {
        Command::Refresh => ritmo.tick(),
        Command::StartFocus(task, planned) => ritmo.start_focus(task, planned).map(drop),
        Command::PauseFocus => ritmo.pause_focus(),
        Command::ResumeFocus => ritmo.resume_focus(),
        Command::FinishFocus => ritmo.finish_focus(),
        Command::FinishReview => ritmo.finish_review(),
        Command::Capture(text) => ritmo.capture(&text).map(drop),
        Command::SaveDraft(text) => ritmo.save_capture_draft(&text),
        Command::Convert(id, draft) => ritmo.convert_to_task(id, draft).map(drop),
        Command::ConvertToEvent(id, draft) => ritmo.convert_to_event(id, draft).map(drop),
        Command::ArchiveItem(id) => ritmo.archive_item(id),
        Command::UnarchiveItem(id) => ritmo.unarchive_item(id),
        Command::CreateTask(draft) => ritmo.create_task(draft).map(drop),
        Command::EditTask(id, revision, draft) => ritmo.edit_task(id, revision, draft),
        Command::CompleteTask(id) => ritmo.complete_task(id),
        Command::ReopenTask(id) => ritmo.reopen_task(id),
        Command::ArchiveTask(id) => ritmo.archive_task(id),
        Command::UnarchiveTask(id) => ritmo.unarchive_task(id),
        Command::PostponeTask(id, day) => ritmo.postpone_task(id, day),
        Command::CreateEvent(draft) => ritmo.create_event(draft).map(drop),
        Command::EditEvent(id, revision, draft) => ritmo.edit(id, revision, draft),
        Command::SkipEventDate(id, date) => ritmo.skip_event_date(id, date),
        Command::ConvertToNote(id) => ritmo.convert_to_note(id).map(drop),
        Command::CreateNote(draft) => ritmo.create_note(draft).map(drop),
        Command::EditNote(id, revision, draft) => ritmo.edit(id, revision, draft),
        Command::CreateProject(draft) => ritmo.create_project(draft).map(drop),
        Command::EditProject(id, revision, draft) => ritmo.edit(id, revision, draft),
        Command::SetProjectState(id, state) => ritmo.set_project_state(id, state),
        Command::CreateRoutine(draft) => ritmo.create_routine(draft).map(drop),
        Command::EditRoutine(id, revision, draft) => ritmo.edit(id, revision, draft),
        Command::MarkRoutine(id, date, mark) => ritmo.mark_routine(id, date, mark),
        Command::ArchiveRecord(id) => match id {
            RecordId::Event(id) => ritmo.archive(id),
            RecordId::Note(id) => ritmo.archive(id),
            RecordId::Project(id) => ritmo.archive(id),
            RecordId::Routine(id) => ritmo.archive(id),
        },
        Command::UnarchiveRecord(id) => match id {
            RecordId::Event(id) => ritmo.unarchive(id),
            RecordId::Note(id) => ritmo.unarchive(id),
            RecordId::Project(id) => ritmo.unarchive(id),
            RecordId::Routine(id) => ritmo.unarchive(id),
        },
        Command::PlanToday(capacity, mode, hours) => ritmo.plan_today(capacity, mode, hours),
        Command::AddToToday(id) => ritmo.add_to_today(id),
        Command::RemoveFromToday(id) => ritmo.remove_from_today(id),
        Command::MoveUpToday(id) => ritmo.move_up_today(id),
        Command::Undo => ritmo.undo().map(drop),
        Command::Export(path) => ritmo.export(&path),
        Command::Backup(path) => ritmo.backup(&path),
        Command::Restore(path) => ritmo.restore(&path),
    }
}
