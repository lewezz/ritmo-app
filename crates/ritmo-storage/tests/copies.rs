//! Export, backup and restore against real files.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use chrono::{NaiveTime, Utc};
use ritmo_app::{AppError, Clock, RepositoryError, Ritmo, Snapshot, UndoKind};
use ritmo_core::{
    Capacity, CapturedText, Estimate, EventDraft, EventKind, Every, LocalDay, NoteDraft, PlanMode,
    ProjectDraft, ProjectState, Repeat, RoutineDraft, RoutineMark, TaskDraft, TimeSpan, Timestamp,
    Title, Weekdays,
};
use ritmo_storage::SqliteRepository;
use rusqlite::Connection;
use tempfile::TempDir;

const MADRID: chrono_tz::Tz = chrono_tz::Europe::Madrid;

#[derive(Clone, Copy)]
struct Fixed(Timestamp);

impl Clock for Fixed {
    fn now(&self) -> Timestamp {
        self.0
    }

    fn timezone(&self) -> chrono_tz::Tz {
        MADRID
    }
}

type App = Ritmo<SqliteRepository, Fixed>;

fn now() -> Timestamp {
    // After midnight in Madrid, still the previous date in UTC.
    "2026-12-28T23:30:00Z".parse().unwrap()
}

fn database(dir: &TempDir) -> PathBuf {
    dir.path().join("ritmo.sqlite3")
}

fn open(dir: &TempDir) -> App {
    Ritmo::new(
        SqliteRepository::open(&database(dir)).unwrap(),
        Fixed(now()),
    )
}

fn title(text: &str) -> Title {
    Title::new(text).unwrap()
}

/// At least one row in every table.
fn fill(app: &mut App) {
    let today = now().with_timezone(&MADRID).date_naive();
    let project = ProjectDraft {
        title: title("Mudanza"),
        outcome: Some("Vivir en León".into()),
        state: ProjectState::Active,
    };
    let project = app.create_project(project).unwrap();
    let mut task = TaskDraft::titled(title("Pagar la señal de Íñigo — 20 €"));
    task.details = "Comillas \" y \\ y\nsaltos 🎉".into();
    task.project = Some(project);
    task.due = Some(
        LocalDay {
            date: today,
            timezone: MADRID,
        }
        .into(),
    );
    let task = app.create_task(task).unwrap();
    app.create_note(NoteDraft {
        title: None,
        body: CapturedText::new("ñandú").unwrap(),
        project: Some(project),
    })
    .unwrap();
    app.create_event(EventDraft {
        title: title("Médico"),
        span: TimeSpan::new(now(), now() + chrono::Duration::hours(1)).unwrap(),
        timezone: MADRID,
        kind: EventKind::Fixed,
        details: String::new(),
        remind_minutes: Some(10),
        repeat: Some(Repeat {
            every: Every::TwoWeeks,
            until: Some(today + chrono::Duration::days(90)),
            skipped: vec![
                today + chrono::Duration::days(14),
                today + chrono::Duration::days(28),
            ],
        }),
    })
    .unwrap();
    let routine = RoutineDraft {
        cue: title("Desayuno"),
        action: title("Mirar el día"),
        minimum: None,
        weekdays: Weekdays::ALL,
        time: NaiveTime::from_hms_opt(8, 30, 0),
        remind: true,
        active: true,
    };
    let routine = app.create_routine(routine).unwrap();
    app.mark_routine(routine, today, Some(RoutineMark::Done))
        .unwrap();
    app.capture("algo suelto").unwrap();
    app.save_capture_draft("a medias").unwrap();
    let capacity = Capacity::from_minutes(60).unwrap();
    app.plan_today(capacity, PlanMode::Normal, None).unwrap();
    app.start_focus(Some(task), Some(Estimate::from_minutes(25).unwrap()))
        .unwrap();
    app.pause_focus().unwrap();
}

/// What must be equal after a restore: everything but the undo history.
fn data(app: &App) -> Snapshot {
    Snapshot {
        undo: None,
        ..app.snapshot().unwrap()
    }
}

fn files(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn is_corrupt(result: Result<(), AppError>) -> bool {
    matches!(
        result,
        Err(AppError::Repository(RepositoryError::Corrupt(_)))
    )
}

#[test]
fn a_backup_restores_everything_and_keeps_what_it_replaces() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let copy = outside.path().join("copia de señal.sqlite3");
    let mut app = open(&dir);
    fill(&mut app);
    let saved = data(&app);
    app.backup(&copy).unwrap();
    // One private file is the whole backup.
    assert_eq!(files(outside.path()), ["copia de señal.sqlite3"]);
    let mode = fs::metadata(&copy).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let bytes = fs::read(&copy).unwrap();

    app.capture("después de la copia").unwrap();
    app.save_capture_draft("escribiendo").unwrap();
    let replaced = data(&app);
    app.restore(&copy).unwrap();
    assert_eq!(data(&app), saved);
    assert_eq!(app.capture_draft().unwrap(), "escribiendo");
    assert!(matches!(app.undo(), Err(AppError::NothingToUndo)));
    // The backup was only read and can be used again.
    assert_eq!(fs::read(&copy).unwrap(), bytes);
    assert_eq!(files(outside.path()).len(), 1);

    // It is really on disk, and it still works.
    app.capture("sigue funcionando").unwrap();
    drop(app);
    let mut app = open(&dir);
    assert_eq!(app.snapshot().unwrap().inbox.len(), 2);
    assert!(!files(dir.path()).iter().any(|name| name.contains(".tmp")));

    // What was replaced can come back.
    let kept = dir.path().join("Backups");
    let [name] = &files(&kept)[..] else {
        panic!("one copy expected")
    };
    assert!(name.starts_with("before-restore-2026-12-28-233000-"));
    app.restore(&kept.join(name)).unwrap();
    assert_eq!(data(&app), replaced);
}

#[test]
fn invalid_backups_change_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let mut app = open(&dir);
    fill(&mut app);
    let before = app.snapshot().unwrap();
    let good = outside.path().join("good");
    app.backup(&good).unwrap();
    let file = |name: &str| outside.path().join(name);

    fs::write(file("empty"), "").unwrap();
    fs::write(file("text"), "not a database, but long enough ".repeat(50)).unwrap();
    let foreign = Connection::open(file("foreign")).unwrap();
    foreign.execute_batch("CREATE TABLE other (x)").unwrap();
    drop(foreign);
    // Half of a real backup.
    let bytes = fs::read(&good).unwrap();
    fs::write(file("cut"), &bytes[..bytes.len() / 2]).unwrap();
    // Valid for SQLite, but not for the rules of the app.
    let change = |name: &str, sql: &str| {
        fs::copy(&good, file(name)).unwrap();
        let db = Connection::open(file(name)).unwrap();
        db.execute_batch(sql).unwrap();
    };
    change("zone", "UPDATE tasks SET due_timezone = 'Moon/Base'");
    change("plan", "UPDATE daily_plans SET timezone = 'Moon/Base'");
    change("missing", "DROP TABLE focus_sessions");
    change(
        "orphan",
        "PRAGMA foreign_keys = OFF; UPDATE notes SET project_id = 'nobody'",
    );
    change("newer", "PRAGMA user_version = 99");

    for name in [
        "empty", "text", "foreign", "cut", "zone", "plan", "missing", "orphan",
    ] {
        assert!(is_corrupt(app.restore(&file(name))), "{name}");
    }
    assert!(matches!(
        app.restore(&file("newer")),
        Err(AppError::Repository(RepositoryError::NewerSchema { .. }))
    ));
    assert!(matches!(
        app.restore(&file("absent")),
        Err(AppError::Repository(RepositoryError::Storage(_)))
    ));
    // Not even the undo history. Nothing was left behind either.
    assert_eq!(app.snapshot().unwrap(), before);
    assert!(!dir.path().join("Backups").exists());
    assert!(!files(dir.path()).iter().any(|name| name.contains(".tmp")));
    assert!(app.undo().is_ok());
}

#[test]
fn one_automatic_backup_a_day_that_can_be_restored() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = open(&dir);
    app.capture("antes").unwrap();
    app.tick().unwrap();
    app.capture("después").unwrap();
    app.tick().unwrap();
    drop(app);
    // The local date, which is not the one in UTC.
    let folder = dir.path().join("Backups");
    assert_eq!(files(&folder), ["automatic-2026-12-29.sqlite3"]);
    // Opening again does not replace the one of the same date.
    let mut app = open(&dir);
    app.tick().unwrap();
    let copy = folder.join("automatic-2026-12-29.sqlite3");
    app.restore(&copy).unwrap();
    assert_eq!(app.snapshot().unwrap().inbox.len(), 1);
    drop(app);

    let repository = SqliteRepository::open(&database(&dir)).unwrap();
    let mut app = Ritmo::new(repository, Fixed(now() + chrono::Duration::days(1)));
    app.tick().unwrap();
    assert!(files(&folder).contains(&"automatic-2026-12-30.sqlite3".into()));
}

#[test]
fn a_failed_automatic_backup_is_said_once_and_stops_nothing() {
    let dir = tempfile::tempdir().unwrap();
    // A file where the folder should be.
    fs::write(dir.path().join("Backups"), "").unwrap();
    let mut app = open(&dir);
    assert!(matches!(app.tick(), Err(AppError::DailyBackup(_))));
    app.tick().unwrap();
    app.capture("sigue").unwrap();
    assert_eq!(app.snapshot().unwrap().inbox.len(), 1);
}

#[test]
fn a_backup_of_the_first_version_is_updated() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old");
    let db = Connection::open(&old).unwrap();
    db.execute_batch(include_str!("../migrations/0001_inbox_and_tasks.sql"))
        .unwrap();
    db.execute_batch(
        "PRAGMA application_id = 0x5249544D; PRAGMA user_version = 1;
         INSERT INTO inbox_items (id, raw_text, state, created_at, updated_at, revision)
         VALUES ('33333333-3333-4333-8333-333333333333', 'año', 'pending', 1, 1, 1)",
    )
    .unwrap();
    drop(db);
    let mut app = open(&dir);
    app.restore(&old).unwrap();
    assert_eq!(app.snapshot().unwrap().inbox[0].text.as_str(), "año");
    assert_eq!(app.snapshot().unwrap().undo, None::<UndoKind>);
}

#[test]
fn copies_never_replace_the_open_database() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = open(&dir);
    app.capture("importante").unwrap();
    let own = |result| matches!(result, Err(AppError::Repository(RepositoryError::OwnFile)));
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(database(&dir), &link).unwrap();
    for path in [database(&dir), link, dir.path().join("ritmo.sqlite3-wal")] {
        assert!(own(app.backup(&path)));
        assert!(own(app.export(&path)));
        assert!(own(app.restore(&path)));
    }
    assert!(app.backup(&dir.path().join("no/folder")).is_err());
    assert_eq!(app.snapshot().unwrap().inbox.len(), 1);
}

#[test]
fn nothing_is_replaced_while_another_program_uses_the_data() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = open(&dir);
    let copy = dir.path().join("copy");
    app.backup(&copy).unwrap();
    app.capture("importante").unwrap();
    let other = Connection::open(database(&dir)).unwrap();
    let count = "SELECT count(*) FROM inbox_items";
    let read = || other.query_row(count, [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(read(), 1);
    assert!(app.restore(&copy).is_err());
    app.capture("otra").unwrap();
    assert_eq!(read(), 2);
}

#[test]
fn a_damaged_database_is_kept_and_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = open(&dir);
    app.capture("importante").unwrap();
    let copy = dir.path().join("copy");
    app.backup(&copy).unwrap();
    drop(app);
    let damaged = "damaged ".repeat(1000);
    fs::write(database(&dir), &damaged).unwrap();
    let path = database(&dir);
    assert!(SqliteRepository::open(&path).is_err());
    // After the attempt: SQLite removes the ones it knows are useless.
    fs::write(dir.path().join("ritmo.sqlite3-wal"), "old").unwrap();

    let bad = dir.path().join("bad");
    fs::write(&bad, "").unwrap();
    assert!(SqliteRepository::open_restoring(&path, &bad, now()).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), damaged);

    let repository = SqliteRepository::open_restoring(&path, &copy, now()).unwrap();
    let app = Ritmo::new(repository, Fixed(now()));
    assert_eq!(app.snapshot().unwrap().inbox[0].text.as_str(), "importante");
    let kept = dir.path().join("Backups");
    let names = files(&kept);
    assert_eq!(names.len(), 2);
    assert_eq!(fs::read_to_string(kept.join(&names[0])).unwrap(), damaged);
}

#[test]
fn the_export_has_every_column_and_exact_text() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = open(&dir);
    fill(&mut app);
    let path = dir.path().join("export.json");
    app.export(&path).unwrap();
    let json = fs::read_to_string(&path).unwrap();
    // Read by SQLite as any other program would.
    let db = Connection::open(database(&dir)).unwrap();
    let value = |path: &str| -> String {
        db.query_row("SELECT json_extract(?1, ?2)", [&json, path], |r| r.get(0))
            .unwrap()
    };
    assert_eq!(value("$.format"), "ritmo-export");
    assert_eq!(value("$.exported_at"), "2026-12-28T23:30:00Z");
    assert_eq!(value("$.tasks[0].title"), "Pagar la señal de Íñigo — 20 €");
    assert_eq!(value("$.tasks[0].due_date"), "2026-12-29");
    assert_eq!(value("$.tasks[0].details"), "Comillas \" y \\ y\nsaltos 🎉");

    // Fails when a migration adds something the export does not have.
    let missing: Vec<String> = db
        .prepare(
            "SELECT t.name || '.' || c.name FROM sqlite_schema t, pragma_table_info(t.name) c
             WHERE t.type = 'table' AND t.name NOT LIKE 'sqlite_%'
               AND json_type(?1, '$.' || t.name || '[0].' || c.name) IS NULL",
        )
        .unwrap()
        .query_map([&json], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn a_thousand_of_each_survive_the_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = open(&dir);
    drop(app);
    let db = Connection::open(database(&dir)).unwrap();
    db.execute_batch(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000)
         INSERT INTO tasks (id, title, details, state, created_at, updated_at, revision)
         SELECT printf('%08x-0000-4000-8000-000000000000', i), 'Tarea ' || i, '', 'open', i, i, 1
         FROM n;
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000)
         INSERT INTO inbox_items (id, raw_text, state, created_at, updated_at, revision)
         SELECT printf('%08x-0000-4000-8000-000000000000', i), 'Idea ' || i, 'pending', i, i, 1
         FROM n;",
    )
    .unwrap();
    drop(db);
    app = open(&dir);
    let time = |name: &str, work: &mut dyn FnMut()| {
        let start = Utc::now();
        work();
        println!("{name}: {} ms", (Utc::now() - start).num_milliseconds());
    };
    let copy = dir.path().join("copy");
    let before = data(&app);
    assert_eq!((before.tasks.len(), before.inbox.len()), (1000, 1000));
    time("snapshot", &mut || drop(app.snapshot().unwrap()));
    time("capture", &mut || {
        app.capture("una más").unwrap();
    });
    time("undo", &mut || drop(app.undo()));
    time("backup", &mut || app.backup(&copy).unwrap());
    time("export", &mut || {
        app.export(&dir.path().join("json")).unwrap();
    });
    let before = data(&app);
    time("restore", &mut || app.restore(&copy).unwrap());
    assert_eq!(data(&app), before);
}
