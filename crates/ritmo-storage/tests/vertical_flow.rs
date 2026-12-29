//! Use cases running against a real SQLite file in a temporary directory.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use chrono::{NaiveDate, NaiveTime};
use ritmo_app::{
    AppError, Command, Event, RepositoryError, Ritmo, Snapshot, SystemClock, UndoKind, Worker,
};
use ritmo_core::{
    DomainError, Due, Estimate, InboxItemId, InboxState, LocalDay, TaskDraft, TaskId, TaskState,
    Title,
};
use ritmo_storage::SqliteRepository;
use tempfile::TempDir;

const CLOCK: SystemClock = SystemClock {
    timezone: || chrono_tz::Europe::Madrid,
};

type App = Ritmo<SqliteRepository, SystemClock>;

struct Profile {
    _dir: TempDir,
    path: PathBuf,
}

impl Profile {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ritmo.sqlite3");
        Self { _dir: dir, path }
    }

    fn open(&self) -> App {
        Ritmo::new(SqliteRepository::open(&self.path).unwrap(), CLOCK)
    }

    fn sql(&self, sql: &str) {
        let db = rusqlite::Connection::open(&self.path).unwrap();
        db.execute_batch(sql).unwrap();
    }
}

fn draft(title: &str) -> TaskDraft {
    TaskDraft::titled(Title::new(title).unwrap())
}

fn item_state(app: &App, id: InboxItemId) -> InboxState {
    let snapshot = app.snapshot().unwrap();
    snapshot.inbox.iter().find(|i| i.id == id).unwrap().state
}

fn task_state(app: &App, id: TaskId) -> TaskState {
    let snapshot = app.snapshot().unwrap();
    snapshot.tasks.iter().find(|t| t.id == id).unwrap().state
}

/// Ignores the parts that legitimately differ between sessions.
fn records(snapshot: Snapshot) -> impl PartialEq + std::fmt::Debug {
    (snapshot.inbox, snapshot.tasks)
}

#[test]
fn m1_acceptance_flow_survives_restarts() {
    let profile = Profile::new();
    let text = "Pay Íñigo’s bill — €20";
    let item = profile.open().capture(text).unwrap();

    let mut app = profile.open();
    assert_eq!(app.snapshot().unwrap().inbox[0].text.as_str(), text);
    let content = TaskDraft {
        next_action: Some("Open the bill".into()),
        details: "Line 1\nLine 2".into(),
        estimate: Some(Estimate::from_minutes(10).unwrap()),
        due: Some(Due {
            day: LocalDay {
                date: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
                timezone: chrono_tz::Europe::Madrid,
            },
            time: NaiveTime::from_hms_opt(18, 30, 0),
        }),
        ..draft("Pay the bill")
    };
    let task = app.convert_to_task(item, content.clone()).unwrap();
    app.complete_task(task).unwrap();
    let before = records(app.snapshot().unwrap());
    drop(app);

    let mut app = profile.open();
    let snapshot = app.snapshot().unwrap();
    assert_eq!(snapshot.tasks[0].content, content);
    assert_eq!(snapshot.inbox[0].text.as_str(), text);
    assert_eq!(snapshot.inbox[0].state, InboxState::ConvertedToTask(task));
    assert_eq!(records(snapshot), before);
    assert!(matches!(
        task_state(&app, task),
        TaskState::Completed { .. }
    ));
    app.reopen_task(task).unwrap();
    drop(app);
    assert_eq!(task_state(&profile.open(), task), TaskState::Open);
}

#[test]
fn undoing_a_conversion_neither_duplicates_nor_loses_text() {
    let profile = Profile::new();
    let mut app = profile.open();
    let item = app.capture("Pay the bill").unwrap();
    app.convert_to_task(item, draft("Another title")).unwrap();
    assert_eq!(app.undo().unwrap(), UndoKind::Convert);

    let snapshot = app.snapshot().unwrap();
    assert_eq!(snapshot.tasks, vec![]);
    assert_eq!(snapshot.inbox.len(), 1);
    assert_eq!(snapshot.inbox[0].text.as_str(), "Pay the bill");
    assert_eq!(snapshot.inbox[0].state, InboxState::Pending);

    app.convert_to_task(item, draft("Pay the bill")).unwrap();
    assert_eq!(app.snapshot().unwrap().tasks.len(), 1);
}

#[test]
fn the_whole_history_can_be_undone_in_order() {
    let profile = Profile::new();
    let mut app = profile.open();
    let item = app.capture("a").unwrap();
    let task = app.convert_to_task(item, draft("a")).unwrap();
    app.edit_task(task, 1, draft("b")).unwrap();
    app.complete_task(task).unwrap();
    app.archive_task(task).unwrap();
    app.unarchive_task(task).unwrap();
    app.reopen_task(task).unwrap();

    use UndoKind::*;
    for expected in [ReopenTask, Unarchive, Archive, CompleteTask] {
        assert_eq!(app.undo().unwrap(), expected);
    }
    assert_eq!(app.snapshot().unwrap().tasks[0].content.title.as_str(), "b");
    assert_eq!(app.undo().unwrap(), EditTask);
    assert_eq!(app.snapshot().unwrap().tasks[0].content.title.as_str(), "a");
    assert_eq!(app.undo().unwrap(), Convert);
    assert_eq!(app.undo().unwrap(), Capture);
    // The text is still there, archived and recoverable.
    assert_eq!(item_state(&app, item), InboxState::Archived);
    assert!(matches!(app.undo(), Err(AppError::NothingToUndo)));
}

#[test]
fn undoing_a_created_task_archives_it() {
    let profile = Profile::new();
    let mut app = profile.open();
    let task = app.create_task(draft("Write to Ana")).unwrap();
    app.undo().unwrap();
    assert!(matches!(task_state(&app, task), TaskState::Archived { .. }));
    app.unarchive_task(task).unwrap();
    assert_eq!(task_state(&app, task), TaskState::Open);
}

#[test]
fn undo_never_discards_changes_made_elsewhere() {
    let profile = Profile::new();
    let mut app = profile.open();
    let item = app.capture("Pay").unwrap();
    let task = app.convert_to_task(item, draft("Pay")).unwrap();
    // A second instance of the app edits the task.
    profile
        .open()
        .edit_task(task, 1, draft("Pay the electricity"))
        .unwrap();

    assert!(matches!(
        app.undo(),
        Err(AppError::Repository(RepositoryError::Conflict))
    ));
    let snapshot = app.snapshot().unwrap();
    assert_eq!(
        snapshot.tasks[0].content.title.as_str(),
        "Pay the electricity"
    );
    // The entry was not half reverted.
    assert_eq!(snapshot.inbox[0].state, InboxState::ConvertedToTask(task));
}

#[test]
fn a_stale_editor_cannot_overwrite() {
    let profile = Profile::new();
    let mut app = profile.open();
    let task = app.create_task(draft("a")).unwrap();
    app.edit_task(task, 1, draft("b")).unwrap();
    assert!(matches!(
        app.edit_task(task, 1, draft("c")),
        Err(AppError::Repository(RepositoryError::Conflict))
    ));
}

#[test]
fn invalid_operations_change_nothing() {
    let profile = Profile::new();
    let mut app = profile.open();
    assert!(matches!(
        app.capture("   "),
        Err(AppError::Domain(DomainError::EmptyText))
    ));
    let item = app.capture("a").unwrap();
    app.archive_item(item).unwrap();
    assert!(app.convert_to_task(item, draft("a")).is_err());
    assert_eq!(app.snapshot().unwrap().tasks, vec![]);
    app.unarchive_item(item).unwrap();
    assert_eq!(item_state(&app, item), InboxState::Pending);
    assert!(matches!(
        app.complete_task(TaskId::random()),
        Err(AppError::NotFound)
    ));
}

#[test]
fn a_failed_conversion_is_rolled_back_completely() {
    let profile = Profile::new();
    let mut app = profile.open();
    let item = app.capture("Pay").unwrap();
    // Makes the second statement of the transaction fail.
    profile.sql(
        "CREATE TRIGGER fail BEFORE UPDATE ON inbox_items
         BEGIN SELECT RAISE(ABORT, 'simulated'); END;",
    );
    assert!(matches!(
        app.convert_to_task(item, draft("Pay")),
        Err(AppError::Repository(RepositoryError::Storage(_)))
    ));
    let snapshot = app.snapshot().unwrap();
    assert_eq!(snapshot.tasks, vec![]);
    assert_eq!(snapshot.inbox[0].state, InboxState::Pending);
    // Only the capture can be undone: the failure left nothing in the history.
    assert_eq!(snapshot.undo, Some(UndoKind::Capture));

    profile.sql("DROP TRIGGER fail");
    app.convert_to_task(item, draft("Pay")).unwrap();
}

#[test]
fn a_temporary_failure_does_not_lose_the_undo() {
    let profile = Profile::new();
    let mut app = profile.open();
    let task = app.create_task(draft("a")).unwrap();
    app.complete_task(task).unwrap();
    profile.sql(
        "CREATE TRIGGER fail BEFORE UPDATE ON tasks
         BEGIN SELECT RAISE(ABORT, 'simulated'); END;",
    );
    assert!(app.undo().is_err());
    profile.sql("DROP TRIGGER fail");
    assert_eq!(app.undo().unwrap(), UndoKind::CompleteTask);
    assert_eq!(task_state(&app, task), TaskState::Open);
}

#[test]
fn a_file_that_is_not_a_database_is_reported_and_kept() {
    let profile = Profile::new();
    let garbage = "esto no es una base de datos ".repeat(100);
    std::fs::write(&profile.path, &garbage).unwrap();
    assert!(matches!(
        SqliteRepository::open(&profile.path),
        Err(RepositoryError::Corrupt(_))
    ));
    assert_eq!(std::fs::read_to_string(&profile.path).unwrap(), garbage);
}

#[test]
fn the_capture_draft_persists() {
    let profile = Profile::new();
    let mut app = profile.open();
    assert_eq!(app.capture_draft().unwrap(), "");
    app.save_capture_draft("half writ").unwrap();
    assert_eq!(profile.open().capture_draft().unwrap(), "half writ");
}

fn spawn(path: &Path) -> (Worker, mpsc::Receiver<Event>) {
    let (tx, rx) = mpsc::channel();
    let path = path.to_owned();
    let worker = Worker::spawn(
        move || Ok(SqliteRepository::open(&path)?),
        CLOCK,
        move |event| tx.send(event).unwrap(),
    )
    .unwrap();
    (worker, rx)
}

#[test]
fn the_worker_answers_after_commit_and_drains_its_queue_on_drop() {
    let profile = Profile::new();
    let wait = Duration::from_secs(10);
    let (worker, events) = spawn(&profile.path);
    assert!(matches!(
        events.recv_timeout(wait),
        Ok(Event::Opened { .. })
    ));
    worker.send(Command::Capture("one".into())).unwrap();
    let Ok(Event::Finished {
        result: Ok(()),
        snapshot: Ok(snapshot),
        ..
    }) = events.recv_timeout(wait)
    else {
        panic!("capture was not confirmed");
    };
    assert_eq!(snapshot.inbox.len(), 1);
    // Already visible to another connection when the confirmation arrives.
    assert_eq!(profile.open().snapshot().unwrap().inbox.len(), 1);

    for n in 0..20 {
        worker.send(Command::Capture(n.to_string())).unwrap();
    }
    drop(worker);
    assert_eq!(profile.open().snapshot().unwrap().inbox.len(), 21);
}

#[test]
fn the_worker_reports_that_storage_cannot_be_opened() {
    let profile = Profile::new();
    let (_worker, events) = spawn(&profile.path.join("missing/dir.sqlite3"));
    assert!(matches!(
        events.recv_timeout(Duration::from_secs(10)),
        Ok(Event::OpenFailed(_))
    ));
}
