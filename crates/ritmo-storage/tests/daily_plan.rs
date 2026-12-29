//! Planning use cases against a real SQLite file, with a clock the test controls.

use std::cell::Cell;
use std::rc::Rc;

use chrono::{Duration, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;
use ritmo_app::{AppError, Clock, Ritmo, Today, UndoKind};
use ritmo_core::{
    Capacity, DailyPlan, DomainError, Estimate, LocalDay, PlanItemState, PlanMode, TaskDraft,
    TaskId, Timestamp, Title,
};
use ritmo_storage::SqliteRepository;
use tempfile::TempDir;

#[derive(Clone)]
struct FakeClock(Rc<Cell<(Timestamp, Tz)>>);

impl FakeClock {
    fn advance(&self, by: Duration) {
        let (now, timezone) = self.0.get();
        self.0.set((now + by, timezone));
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        self.0.get().0
    }
    fn timezone(&self) -> Tz {
        self.0.get().1
    }
}

struct World {
    dir: TempDir,
    clock: FakeClock,
}

type App = Ritmo<SqliteRepository, FakeClock>;

impl World {
    fn new() -> Self {
        let now = Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap();
        Self {
            dir: tempfile::tempdir().unwrap(),
            clock: FakeClock(Rc::new(Cell::new((now, chrono_tz::Europe::Madrid)))),
        }
    }

    fn open(&self) -> App {
        let path = self.dir.path().join("ritmo.sqlite3");
        Ritmo::new(SqliteRepository::open(&path).unwrap(), self.clock.clone())
    }
}

fn day(offset: i64) -> LocalDay {
    LocalDay {
        date: NaiveDate::from_ymd_opt(2026, 12, 28).unwrap() + Duration::days(offset),
        timezone: chrono_tz::Europe::Madrid,
    }
}

fn draft(title: &str, minutes: u32) -> TaskDraft {
    TaskDraft {
        estimate: Some(Estimate::from_minutes(minutes).unwrap()),
        ..TaskDraft::titled(Title::new(title).unwrap())
    }
}

fn capacity(minutes: u32) -> Capacity {
    Capacity::from_minutes(minutes).unwrap()
}

fn today(app: &App) -> Today {
    app.snapshot().unwrap().today
}

fn plan(app: &App) -> DailyPlan {
    today(app).plan.unwrap()
}

fn selected(app: &App) -> Vec<TaskId> {
    plan(app).selected().collect()
}

/// Tasks A, B, C and D of the development plan.
fn example(app: &mut App) -> [TaskId; 4] {
    let a = TaskDraft {
        due: Some(day(-1).into()),
        ..draft("A", 15)
    };
    let b = TaskDraft {
        due: Some(day(0).into()),
        ..draft("B", 20)
    };
    let c = TaskDraft {
        important: true,
        ..draft("C", 30)
    };
    [a, b, c, draft("D", 10)].map(|draft| app.create_task(draft).unwrap())
}

#[test]
fn m2_acceptance_the_accepted_plan_survives_a_restart() {
    let world = World::new();
    let mut app = world.open();
    let [a, b, c, d] = example(&mut app);
    assert_eq!(today(&app).plan, None);
    app.plan_today(capacity(60), PlanMode::Normal, None)
        .unwrap();
    assert_eq!(selected(&app), [a, b, d]);

    // The user replaces D by C, although it does not fit.
    app.remove_from_today(d).unwrap();
    app.add_to_today(c).unwrap();
    app.move_up_today(c).unwrap();
    let before = plan(&app);
    drop(app);

    let mut app = world.open();
    assert_eq!(plan(&app), before);
    assert_eq!(selected(&app), [a, c, b]);
    assert!(today(&app).proposal.free_minutes < 0);

    // A new proposal respects both decisions.
    app.plan_today(capacity(100), PlanMode::Normal, None)
        .unwrap();
    assert_eq!(selected(&app), [c, a, b]);
    assert!(!selected(&app).contains(&d));
}

#[test]
fn planning_never_changes_tasks() {
    let world = World::new();
    let mut app = world.open();
    example(&mut app);
    let before = app.snapshot().unwrap().tasks;
    app.plan_today(capacity(60), PlanMode::Minimal, None)
        .unwrap();
    assert_eq!(app.snapshot().unwrap().tasks, before);
}

#[test]
fn completing_updates_the_plan_and_undo_restores_both() {
    let world = World::new();
    let mut app = world.open();
    let [a, b, _, d] = example(&mut app);
    app.plan_today(capacity(60), PlanMode::Normal, None)
        .unwrap();
    let before = plan(&app);
    app.complete_task(a).unwrap();
    // Nothing takes the free place by itself.
    assert_eq!(selected(&app), [b, d]);
    assert_eq!(plan(&app).items[0].state, PlanItemState::Done);

    app.undo().unwrap();
    assert_eq!(plan(&app), before);

    // Reopening is not undoing: it does not plan the task again.
    app.complete_task(a).unwrap();
    app.reopen_task(a).unwrap();
    assert_eq!(selected(&app), [b, d]);
    // Unless the user asks for it, without duplicating it.
    app.add_to_today(a).unwrap();
    assert_eq!(selected(&app), [b, d, a]);
    assert_eq!(plan(&app).items.len(), 3);
}

#[test]
fn postponing_waiting_and_archiving_leave_today() {
    let world = World::new();
    let mut app = world.open();
    let [a, b, _, d] = example(&mut app);
    app.plan_today(capacity(60), PlanMode::Normal, None)
        .unwrap();
    app.postpone_task(a, day(1)).unwrap();
    let waiting = TaskDraft {
        waiting_for: Some("the account number".into()),
        ..draft("D", 10)
    };
    app.edit_task(d, 1, waiting).unwrap();
    assert_eq!(selected(&app), [b]);
    app.archive_task(b).unwrap();
    assert!(selected(&app).is_empty());

    // The deadline did not move and it is still visible.
    let snapshot = app.snapshot().unwrap();
    let task = snapshot.tasks.iter().find(|t| t.id == a).unwrap();
    assert_eq!(task.content.due, Some(day(-1).into()));
    assert_eq!(snapshot.today.proposal.attention[0].task, a);

    use UndoKind::*;
    for expected in [Archive, EditTask, Postpone] {
        assert_eq!(app.undo().unwrap(), expected);
    }
    assert_eq!(selected(&app), [a, b, d]);
    assert_eq!(app.undo().unwrap(), ChangePlan);
    assert_eq!(today(&app).plan, None);
}

#[test]
fn a_fourth_priority_is_refused() {
    let world = World::new();
    let mut app = world.open();
    let [a, b, c, d] = example(&mut app);
    for id in [a, b, c] {
        app.add_to_today(id).unwrap();
    }
    assert!(matches!(
        app.add_to_today(d),
        Err(AppError::Domain(DomainError::PlanFull { max: 3 }))
    ));
    assert_eq!(selected(&app), [a, b, c]);
}

#[test]
fn a_new_day_starts_without_yesterdays_leftovers() {
    let world = World::new();
    let mut app = world.open();
    example(&mut app);
    app.plan_today(capacity(60), PlanMode::Minimal, None)
        .unwrap();
    world.clock.advance(Duration::days(1));
    let next = today(&app);
    assert_eq!(next.plan, None);
    assert!(!next.returning);
    // Remembers the time, not the exceptional mode.
    assert_eq!(next.capacity, capacity(60));
    assert_eq!(next.mode, PlanMode::Normal);
}

#[test]
fn coming_back_after_days_offers_a_short_plan_and_moves_nothing() {
    let world = World::new();
    let mut app = world.open();
    for n in 0..30 {
        let task = TaskDraft {
            due: (n % 2 == 0).then(|| day(1).into()),
            ..draft(&n.to_string(), 10)
        };
        app.create_task(task).unwrap();
    }
    let tasks = app.snapshot().unwrap().tasks;
    drop(app);

    world.clock.advance(Duration::days(2));
    assert!(!today(&world.open()).returning);
    world.clock.advance(Duration::days(1));
    let mut app = world.open();
    let back = today(&app);
    assert!(back.returning);
    assert_eq!(back.plan, None);
    assert_eq!(back.proposal.suggestions.len(), 3);
    assert_eq!(app.snapshot().unwrap().tasks, tasks);

    app.plan_today(back.capacity, back.mode, back.hours)
        .unwrap();
    assert!(!today(&app).returning);
}

#[test]
fn travelling_changes_the_date_but_not_the_stored_plan() {
    let world = World::new();
    let mut app = world.open();
    let [a, ..] = example(&mut app);
    app.add_to_today(a).unwrap();
    let stored = plan(&app);
    let (now, madrid) = world.clock.0.get();
    // 18:00 in Tokyo is the same date; Kiritimati is already on the next one.
    world.clock.0.set((now, chrono_tz::Asia::Tokyo));
    assert_eq!(plan(&app), stored);
    let later = now + Duration::hours(4);
    world.clock.0.set((later, chrono_tz::Pacific::Kiritimati));
    assert_eq!(today(&app).plan, None);
    world.clock.0.set((later, madrid));
    assert_eq!(plan(&app), stored);
}
