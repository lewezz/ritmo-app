//! Appointments, time blocks and a whole day of use against a real SQLite file.

use std::cell::Cell;
use std::rc::Rc;

use chrono::{Duration, NaiveTime, TimeZone, Utc};
use chrono_tz::{Europe::Madrid, Tz};
use ritmo_app::{AppError, Clock, RepositoryError, Ritmo, UndoKind};
use ritmo_core::{
    CalendarEvent, Capacity, DomainError, Due, Estimate, EventDraft, EventKind, InboxState,
    LocalDay, PlanMode, Rank, TaskDraft, TaskId, TimeSpan, Timestamp, Title, WorkHours,
};
use ritmo_storage::SqliteRepository;
use tempfile::TempDir;

#[derive(Clone)]
struct FakeClock(Rc<Cell<Timestamp>>);

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        self.0.get()
    }
    fn timezone(&self) -> Tz {
        Madrid
    }
}

type App = Ritmo<SqliteRepository, FakeClock>;

struct World {
    dir: TempDir,
    clock: FakeClock,
}

/// Instant of a time in Madrid on 28 December 2026.
fn at(hour: u32, minute: u32) -> Timestamp {
    let local = Madrid.with_ymd_and_hms(2026, 12, 28, hour, minute, 0);
    local.unwrap().with_timezone(&Utc)
}

impl World {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            clock: FakeClock(Rc::new(Cell::new(at(8, 0)))),
        }
    }

    fn open(&self) -> App {
        let path = self.dir.path().join("ritmo.sqlite3");
        Ritmo::new(SqliteRepository::open(&path).unwrap(), self.clock.clone())
    }
}

fn event(title: &str, from: Timestamp, to: Timestamp, kind: EventKind) -> EventDraft {
    EventDraft {
        title: Title::new(title).unwrap(),
        span: TimeSpan::new(from, to).unwrap(),
        timezone: Madrid,
        kind,
        remind_minutes: None,
        repeat: None,
        details: "Room ñ\nsecond line".into(),
    }
}

fn task(title: &str, minutes: u32) -> TaskDraft {
    TaskDraft {
        estimate: Some(Estimate::from_minutes(minutes).unwrap()),
        ..TaskDraft::titled(Title::new(title).unwrap())
    }
}

fn events(app: &App) -> Vec<CalendarEvent> {
    app.snapshot().unwrap().events
}

fn selected(app: &App) -> Vec<TaskId> {
    let plan = app.snapshot().unwrap().today.plan.unwrap();
    plan.selected().collect()
}

#[test]
fn events_are_created_edited_archived_and_undone() {
    let world = World::new();
    let mut app = world.open();
    let draft = event("Dentist", at(10, 0), at(11, 0), EventKind::Fixed);
    let id = app.create_event(draft.clone()).unwrap();
    let moved = event("Dentist", at(12, 0), at(13, 0), EventKind::Fixed);
    app.edit(id, 1, moved.clone()).unwrap();
    // A form opened before that edit cannot overwrite it.
    assert!(matches!(
        app.edit(id, 1, draft.clone()),
        Err(AppError::Repository(RepositoryError::Conflict))
    ));
    app.archive(id).unwrap();
    assert!(matches!(
        app.archive(id),
        Err(AppError::Domain(DomainError::InvalidTransition))
    ));
    let before = events(&app);
    assert_eq!((&before[0].content, before[0].archived), (&moved, true));
    drop(app);
    let mut app = world.open();
    assert_eq!(events(&app), before);
    app.unarchive(id).unwrap();

    let mut app = world.open();
    let second = app.create_event(draft.clone()).unwrap();
    app.edit(second, 1, moved).unwrap();
    app.archive(second).unwrap();
    use UndoKind::*;
    for expected in [Archive, Edit] {
        assert_eq!(app.undo().unwrap(), expected);
    }
    let restored = events(&app).into_iter().find(|e| e.id == second).unwrap();
    assert_eq!((restored.content, restored.archived), (draft, false));
    // Undoing the creation keeps what was written, archived.
    assert_eq!(app.undo().unwrap(), CreateEvent);
    let archived = events(&app).into_iter().find(|e| e.id == second).unwrap();
    assert!(archived.archived);
}

#[test]
fn an_entry_becomes_an_appointment_and_back() {
    let world = World::new();
    let mut app = world.open();
    let item = app.capture("  Dentist on Monday ñ ").unwrap();
    let draft = event("Dentist", at(10, 0), at(11, 0), EventKind::Fixed);
    let id = app.convert_to_event(item, draft.clone()).unwrap();
    let snapshot = world.open().snapshot().unwrap();
    assert_eq!(snapshot.inbox[0].state, InboxState::ConvertedToEvent(id));
    assert_eq!(snapshot.inbox[0].text.as_str(), "  Dentist on Monday ñ ");
    assert_eq!(snapshot.events[0].content, draft);

    assert_eq!(app.undo().unwrap(), UndoKind::ConvertToEvent);
    let snapshot = app.snapshot().unwrap();
    assert_eq!(snapshot.inbox[0].state, InboxState::Pending);
    assert!(snapshot.events.is_empty());

    // Edited in another session: undoing would lose that edit.
    let id = app.convert_to_event(item, draft.clone()).unwrap();
    let moved = event("Dentist", at(12, 0), at(13, 0), EventKind::Fixed);
    world.open().edit(id, 1, moved).unwrap();
    assert!(matches!(
        app.undo(),
        Err(AppError::Repository(RepositoryError::Conflict))
    ));
    let snapshot = app.snapshot().unwrap();
    assert_eq!(snapshot.events.len(), 1);
    assert_eq!(snapshot.inbox[0].state, InboxState::ConvertedToEvent(id));
}

#[test]
fn undoing_reaches_a_conversion_whose_task_had_a_block() {
    let world = World::new();
    let mut app = world.open();
    let item = app.capture("Write the report").unwrap();
    let id = app.convert_to_task(item, task("Write", 30)).unwrap();
    let block = event("Write", at(9, 0), at(9, 30), EventKind::Planned(Some(id)));
    app.create_event(block.clone()).unwrap();
    app.undo().unwrap();
    app.undo().unwrap();
    let snapshot = app.snapshot().unwrap();
    assert!(snapshot.tasks.is_empty());
    assert_eq!(snapshot.inbox[0].state, InboxState::Pending);

    // A block made in another session keeps the task.
    let id = app.convert_to_task(item, task("Write", 30)).unwrap();
    let kind = EventKind::Planned(Some(id));
    world
        .open()
        .create_event(EventDraft { kind, ..block })
        .unwrap();
    assert!(matches!(
        app.undo(),
        Err(AppError::Repository(RepositoryError::Conflict))
    ));
    assert_eq!(app.snapshot().unwrap().tasks.len(), 1);
}

/// The acceptance of M3: one working day from start to end, reopening the app
/// between steps as if it had been closed.
#[test]
fn a_whole_day() {
    let world = World::new();

    // 08:00. Everything on their mind goes to the inbox, and gets clarified.
    let mut app = world.open();
    let captured = ["Meeting with Íñigo", "Pay the bill", "Write the report"]
        .map(|text| app.capture(text).unwrap());
    let meeting = event("Meeting", at(10, 0), at(11, 0), EventKind::Fixed);
    app.convert_to_event(captured[0], meeting).unwrap();
    let call = event("Call", at(10, 30), at(11, 30), EventKind::Fixed);
    app.create_event(call).unwrap();
    let bill = TaskDraft {
        due: Some(Due {
            day: LocalDay {
                date: at(8, 0).with_timezone(&Madrid).date_naive(),
                timezone: Madrid,
            },
            time: NaiveTime::from_hms_opt(12, 0, 0),
        }),
        ..task("Pay the bill", 15)
    };
    let bill = app.convert_to_task(captured[1], bill).unwrap();
    let report = app
        .convert_to_task(captured[2], task("Write the report", 90))
        .unwrap();
    let appointments = events(&app);

    // Without hours, the declared time is the only limit.
    let today = app.snapshot().unwrap().today;
    assert_eq!((today.hours, today.proposal.budget), (None, 96));
    assert_eq!(today.proposal.booked_minutes, 90);

    // From 9 to 13 there are 240 minutes, 90 of them taken once.
    let mut app = world.open();
    let capacity = Capacity::from_minutes(240).unwrap();
    let hours = WorkHours::new(9 * 60, 13 * 60).unwrap();
    app.plan_today(capacity, PlanMode::Normal, Some(hours))
        .unwrap();
    let proposal = app.snapshot().unwrap().today.proposal;
    assert_eq!((proposal.open_minutes, proposal.budget), (Some(150), 120));
    assert_eq!(selected(&app), [bill, report]);
    let slots: Vec<_> = proposal.suggestions.iter().map(|s| s.slot).collect();
    assert_eq!(slots[0], TimeSpan::new(at(9, 0), at(9, 15)).ok());
    assert_eq!(slots[1], TimeSpan::new(at(11, 30), at(13, 0)).ok());

    // They reserve that time. The plan does not count it twice.
    let mut app = world.open();
    let block = EventKind::Planned(Some(report));
    app.create_event(event("Report", at(11, 30), at(13, 0), block))
        .unwrap();
    let reserved = app.snapshot().unwrap().today.proposal;
    assert_eq!(reserved.free_minutes, proposal.free_minutes);

    // 12:30. The bill was forgotten: it is overdue, and visible.
    world.clock.0.set(at(12, 30));
    let mut app = world.open();
    let late = app.snapshot().unwrap().today.proposal;
    assert_eq!(late.attention[0].task, bill);
    assert_eq!(late.attention[0].rank, Rank::Overdue);
    app.complete_task(bill).unwrap();
    app.complete_task(report).unwrap();
    assert!(selected(&app).is_empty());

    // No appointment changed with any of this.
    let mut app = world.open();
    app.plan_today(capacity, PlanMode::Normal, Some(hours))
        .unwrap();
    let kept: Vec<_> = events(&app)
        .into_iter()
        .filter(|e| e.content.kind == EventKind::Fixed)
        .collect();
    assert_eq!(kept, appointments);

    // The next day starts clean and remembers the hours.
    world.clock.0.set(at(8, 0) + Duration::days(1));
    let next = world.open().snapshot().unwrap().today;
    assert_eq!((next.plan, next.hours), (None, Some(hours)));
    assert_eq!(next.proposal.open_minutes, Some(240));
    assert_eq!(next.proposal.booked_minutes, 0);
}

#[test]
fn one_date_of_a_series_can_be_skipped_and_undone() {
    let world = World::new();
    let mut app = world.open();
    let mut class = event("Class", at(9, 0), at(10, 0), EventKind::Fixed);
    let once = app.create_event(class.clone()).unwrap();
    let start = class.span.start();
    let date = start.with_timezone(&class.timezone).date_naive();
    assert!(app.skip_event_date(once, date).is_err());

    class.repeat = Some(ritmo_core::Repeat {
        every: ritmo_core::Every::Week,
        until: None,
        skipped: vec![],
    });
    let id = app.create_event(class.clone()).unwrap();
    let next = date + Duration::weeks(1);
    app.skip_event_date(id, next).unwrap();
    // Twice is refused, and changes nothing.
    assert!(app.skip_event_date(id, next).is_err());
    drop(app);
    let mut app = world.open();
    let skipped = |app: &App| -> Vec<chrono::NaiveDate> {
        let event = events(app)
            .into_iter()
            .find(|event| event.id == id)
            .unwrap();
        event.content.repeat.unwrap().skipped
    };
    assert_eq!(skipped(&app), [next]);
    app.skip_event_date(id, date).unwrap();
    assert_eq!(skipped(&app), [date, next]);
    app.undo().unwrap();
    assert_eq!(skipped(&app), [next]);

    // Time reserved for a task does not repeat: the storage refuses it.
    class.kind = EventKind::Planned(None);
    assert!(app.create_event(class).is_err());
}
