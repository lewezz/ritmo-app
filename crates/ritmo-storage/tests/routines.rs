//! Routines and reminders against a real SQLite file.

use chrono::{Duration, NaiveTime, Utc};
use ritmo_app::{Clock, Ritmo, SystemClock, UndoKind};
use ritmo_core::{RoutineDraft, RoutineMark, TaskDraft, Timestamp, Title, Weekdays};
use ritmo_storage::SqliteRepository;
use tempfile::TempDir;

/// The day is set by the test; the zone is always Madrid.
#[derive(Clone, Copy)]
struct Fixed(Timestamp);

impl Clock for Fixed {
    fn now(&self) -> Timestamp {
        self.0
    }

    fn timezone(&self) -> chrono_tz::Tz {
        chrono_tz::Europe::Madrid
    }
}

fn open<C: Clock>(dir: &TempDir, clock: C) -> Ritmo<SqliteRepository, C> {
    let path = dir.path().join("ritmo.sqlite3");
    Ritmo::new(SqliteRepository::open(&path).unwrap(), clock)
}

fn breakfast() -> RoutineDraft {
    RoutineDraft {
        cue: Title::new("I finish breakfast").unwrap(),
        action: Title::new("review Today").unwrap(),
        minimum: Some("Read one line".into()),
        weekdays: Weekdays::ALL,
        time: NaiveTime::from_hms_opt(8, 30, 0),
        remind: true,
        active: true,
    }
}

#[test]
fn an_omitted_routine_leaves_no_backlog() {
    let dir = tempfile::tempdir().unwrap();
    let monday: Timestamp = "2026-12-28T09:00:00Z".parse().unwrap();
    let mut app = open(&dir, Fixed(monday));
    let id = app.create_routine(breakfast()).unwrap();
    let today = monday.date_naive();
    app.mark_routine(id, today, Some(RoutineMark::Skipped))
        .unwrap();
    assert!(
        app.mark_routine(id, today, Some(RoutineMark::Skipped))
            .is_err()
    );
    let tomorrow = today + Duration::days(1);
    assert!(
        app.mark_routine(id, tomorrow, Some(RoutineMark::Done))
            .is_err()
    );

    // Five dates later, having said nothing in between.
    let app = open(&dir, Fixed(monday + Duration::days(5)));
    let snapshot = app.snapshot().unwrap();
    assert_eq!(snapshot.routines[0].content, breakfast());
    assert_eq!(snapshot.records.len(), 1);
    assert_eq!(snapshot.records[0].mark, RoutineMark::Skipped);
    assert!(snapshot.tasks.is_empty());
    assert!(snapshot.today.proposal.suggestions.is_empty());
    assert!(snapshot.today.proposal.attention.is_empty());
}

#[test]
fn what_was_said_can_be_changed_cleared_and_undone() {
    let dir = tempfile::tempdir().unwrap();
    let now: Timestamp = "2026-12-28T09:00:00Z".parse().unwrap();
    let mut app = open(&dir, Fixed(now));
    let id = app.create_routine(breakfast()).unwrap();
    let today = now.date_naive();
    let mark = |app: &Ritmo<_, Fixed>| {
        let snapshot = app.snapshot().unwrap();
        snapshot.records.first().map(|record| record.mark)
    };
    app.mark_routine(id, today, Some(RoutineMark::Skipped))
        .unwrap();
    app.mark_routine(id, today, Some(RoutineMark::Done))
        .unwrap();
    app.mark_routine(id, today, None).unwrap();
    assert_eq!(mark(&app), None);
    assert_eq!(app.undo().unwrap(), UndoKind::MarkRoutine);
    assert_eq!(mark(&app), Some(RoutineMark::Done));
    // Changed somewhere else meanwhile: undoing does not overwrite it.
    open(&dir, Fixed(now))
        .mark_routine(id, today, None)
        .unwrap();
    assert!(app.undo().is_err());
    assert_eq!(mark(&app), None);
}

#[test]
fn the_reminder_of_a_task_is_stored() {
    let dir = tempfile::tempdir().unwrap();
    let clock = SystemClock {
        timezone: || chrono_tz::Europe::Madrid,
    };
    let at = clock.now() + Duration::hours(2);
    assert!(at > Utc::now());
    let mut draft = TaskDraft::titled(Title::new("Call").unwrap());
    draft.remind_at = Some(at);
    open(&dir, clock).create_task(draft).unwrap();
    let snapshot = open(&dir, clock).snapshot().unwrap();
    assert_eq!(snapshot.tasks[0].content.remind_at, Some(at));
}
