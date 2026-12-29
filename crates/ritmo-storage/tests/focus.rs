//! Focus sessions and the weekly review against a real SQLite file.

use std::cell::Cell;
use std::rc::Rc;

use chrono::Duration;
use ritmo_app::{AppError, Clock, Ritmo};
use ritmo_core::{DomainError, Estimate, FocusState, TaskDraft, TaskState, Timestamp, Title};
use ritmo_storage::SqliteRepository;
use tempfile::TempDir;

/// A clock the test moves.
#[derive(Clone)]
struct Moving(Rc<Cell<Timestamp>>);

impl Moving {
    fn new() -> Self {
        Self(Rc::new(Cell::new("2026-12-28T09:00:00Z".parse().unwrap())))
    }

    fn advance(&self, seconds: i64) {
        self.0.set(self.0.get() + Duration::seconds(seconds));
    }
}

impl Clock for Moving {
    fn now(&self) -> Timestamp {
        self.0.get()
    }

    fn timezone(&self) -> chrono_tz::Tz {
        chrono_tz::Europe::Madrid
    }
}

fn open(dir: &TempDir, clock: &Moving) -> Ritmo<SqliteRepository, Moving> {
    let path = dir.path().join("ritmo.sqlite3");
    Ritmo::new(SqliteRepository::open(&path).unwrap(), clock.clone())
}

fn titled(title: &str) -> TaskDraft {
    TaskDraft::titled(Title::new(title).unwrap())
}

#[test]
fn a_session_never_completes_its_task() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Moving::new();
    let mut app = open(&dir, &clock);
    let task = app.create_task(titled("Write")).unwrap();
    let two = Estimate::from_minutes(2).unwrap();
    app.start_focus(Some(task), Some(two)).unwrap();
    assert!(matches!(
        app.start_focus(None, None),
        Err(AppError::Domain(DomainError::SessionOpen))
    ));
    for _ in 0..3 {
        clock.advance(60);
        app.tick().unwrap();
    }
    let session = app.snapshot().unwrap().focus.unwrap();
    assert!(session.reached_plan() && session.is_running());
    app.finish_focus().unwrap();
    let snapshot = app.snapshot().unwrap();
    assert_eq!(snapshot.focus, None);
    assert_eq!(snapshot.tasks[0].state, TaskState::Open);
    assert_eq!(snapshot.tasks[0].revision, 1);
    app.start_focus(None, None).unwrap();
}

#[test]
fn reopening_shows_an_interrupted_session_without_inventing_time() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Moving::new();
    let mut app = open(&dir, &clock);
    app.start_focus(None, None).unwrap();
    clock.advance(60);
    app.tick().unwrap();
    // Killed here, and opened again half a minute later.
    drop(app);
    clock.advance(30);
    let mut app = open(&dir, &clock);
    app.recover().unwrap();
    let session = app.snapshot().unwrap().focus.unwrap();
    assert_eq!(session.active_seconds, 60);
    assert_eq!(session.state, FocusState::Paused { interrupted: true });
    app.resume_focus().unwrap();
    clock.advance(10);
    app.pause_focus().unwrap();
    // A pause made by the user is not an interruption.
    app.recover().unwrap();
    let session = app.snapshot().unwrap().focus.unwrap();
    assert_eq!(session.active_seconds, 70);
    assert_eq!(session.state, FocusState::Paused { interrupted: false });
}

#[test]
fn undoing_a_conversion_keeps_the_session_of_its_task() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = open(&dir, &Moving::new());
    let item = app.capture("write").unwrap();
    let task = app.convert_to_task(item, titled("Write")).unwrap();
    app.start_focus(Some(task), None).unwrap();
    app.undo().unwrap();
    let snapshot = app.snapshot().unwrap();
    assert!(snapshot.tasks.is_empty());
    assert_eq!(snapshot.focus.unwrap().task, None);
}

#[test]
fn the_date_of_the_review_is_kept_and_nothing_else_changes() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Moving::new();
    let mut app = open(&dir, &clock);
    app.create_task(titled("Write")).unwrap();
    let before = app.snapshot().unwrap();
    assert_eq!(before.last_review, None);
    app.finish_review().unwrap();
    let after = open(&dir, &clock).snapshot().unwrap();
    assert_eq!(after.last_review, Some(clock.now().date_naive()));
    assert_eq!(after.tasks, before.tasks);
}
