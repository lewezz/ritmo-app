use ritmo_app::RepositoryError;
use rusqlite::{Connection, TransactionBehavior};

use crate::storage_error;

/// Marks the file as a Ritmo database ("RITM"), so another one is never migrated by mistake.
const APPLICATION_ID: i64 = 0x5249_544D;

/// `MIGRATIONS[n]` upgrades the schema from version `n` to `n + 1`.
/// Append only: a published migration must never be edited.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_inbox_and_tasks.sql"),
    include_str!("../migrations/0002_daily_plan.sql"),
    include_str!("../migrations/0003_calendar.sql"),
    include_str!("../migrations/0004_notes_and_projects.sql"),
    include_str!("../migrations/0005_routines_and_reminders.sql"),
    include_str!("../migrations/0006_focus_sessions.sql"),
    include_str!("../migrations/0007_repeating_events.sql"),
];

pub(crate) fn migrate(connection: &mut Connection) -> Result<(), RepositoryError> {
    apply(connection, MIGRATIONS)
}

fn apply(connection: &mut Connection, migrations: &[&str]) -> Result<(), RepositoryError> {
    let supported = migrations.len() as i64;
    // Immediate: two processes opening a new database must not both migrate it.
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(storage_error)?;
    let version = pragma(&tx, "user_version")?;
    let application_id = pragma(&tx, "application_id")?;
    let objects: i64 = tx
        .query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))
        .map_err(storage_error)?;

    let brand_new = objects == 0 && version == 0 && application_id == 0;
    if !brand_new && application_id != APPLICATION_ID {
        return Err(RepositoryError::Corrupt("not a Ritmo database".into()));
    }
    if version > supported {
        return Err(RepositoryError::NewerSchema {
            found: version,
            supported,
        });
    }
    let start = usize::try_from(version)
        .map_err(|_| RepositoryError::Corrupt(format!("schema version {version}")))?;
    for migration in &migrations[start..] {
        tx.execute_batch(migration).map_err(storage_error)?;
    }
    tx.pragma_update(None, "application_id", APPLICATION_ID)
        .map_err(storage_error)?;
    tx.pragma_update(None, "user_version", supported)
        .map_err(storage_error)?;
    tx.commit().map_err(storage_error)
}

/// False also for an empty file.
pub(crate) fn is_ritmo(connection: &Connection) -> Result<bool, RepositoryError> {
    Ok(pragma(connection, "application_id")? == APPLICATION_ID)
}

fn pragma(connection: &Connection, name: &str) -> Result<i64, RepositoryError> {
    connection
        .pragma_query_value(None, name, |row| row.get(0))
        .map_err(storage_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_only_pending_migrations_and_keeps_data() {
        let mut db = Connection::open_in_memory().unwrap();
        let first = "CREATE TABLE a (x INTEGER); INSERT INTO a VALUES (7);";
        apply(&mut db, &[first]).unwrap();
        apply(
            &mut db,
            &[first, "ALTER TABLE a ADD COLUMN y INTEGER DEFAULT 1;"],
        )
        .unwrap();
        let row: (i64, i64) = db
            .query_row("SELECT x, y FROM a", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(row, (7, 1));
        assert_eq!(pragma(&db, "user_version").unwrap(), 2);
    }

    #[test]
    fn a_database_from_the_first_version_keeps_its_records() {
        let mut db = Connection::open_in_memory().unwrap();
        apply(&mut db, &MIGRATIONS[..1]).unwrap();
        db.execute_batch(
            "INSERT INTO tasks (id, title, details, state, created_at, updated_at, revision)
             VALUES ('x', 'Pay', '', 'open', 1, 1, 1);
             INSERT INTO inbox_items
                 (id, raw_text, state, task_id, created_at, updated_at, revision)
             VALUES ('i', 'Pay!', 'processed', 'x', 1, 2, 2),
                    ('j', ' Call ', 'pending', NULL, 3, 3, 1)",
        )
        .unwrap();
        migrate(&mut db).unwrap();
        let row: (String, bool, Option<String>) = db
            .query_row("SELECT title, important, waiting_for FROM tasks", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
        assert_eq!(row, ("Pay".into(), false, None));
        let inbox: Vec<(String, String, Option<String>, i64)> = db
            .prepare("SELECT raw_text, state, task_id, revision FROM inbox_items ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            inbox,
            [
                ("Pay!".into(), "processed".into(), Some("x".into()), 2),
                (" Call ".into(), "pending".into(), None, 1),
            ]
        );
    }

    #[test]
    fn entries_made_appointments_before_notes_existed_are_kept() {
        let mut db = Connection::open_in_memory().unwrap();
        apply(&mut db, &MIGRATIONS[..3]).unwrap();
        db.execute_batch(
            "INSERT INTO calendar_events
                 (id, title, starts_at, ends_at, timezone, kind, details, archived,
                  created_at, updated_at, revision)
             VALUES ('e', 'Dentist', 1, 2, 'UTC', 'fixed', '', 0, 1, 1, 1);
             INSERT INTO inbox_items
                 (id, raw_text, state, event_id, created_at, updated_at, revision)
             VALUES ('i', 'dentist', 'processed', 'e', 1, 2, 2)",
        )
        .unwrap();
        migrate(&mut db).unwrap();
        let row: (String, String, Option<String>) = db
            .query_row(
                "SELECT raw_text, event_id, note_id FROM inbox_items",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(row, ("dentist".into(), "e".into(), None));
    }

    #[test]
    fn time_reserved_before_appointments_could_repeat_is_kept() {
        let mut db = Connection::open_in_memory().unwrap();
        apply(&mut db, &MIGRATIONS[..6]).unwrap();
        db.execute_batch(
            "INSERT INTO calendar_events
                 (id, title, starts_at, ends_at, timezone, kind, details, archived,
                  created_at, updated_at, revision)
             VALUES ('a', 'Dentist', 1, 2, 'UTC', 'fixed', '', 0, 1, 1, 1),
                    ('b', 'Work', 1, 2, 'UTC', 'planned', '', 0, 1, 1, 1)",
        )
        .unwrap();
        migrate(&mut db).unwrap();
        let count = "SELECT count(*) FROM calendar_events WHERE repeat_days IS NULL";
        let kept: i64 = db.query_row(count, [], |r| r.get(0)).unwrap();
        assert_eq!(kept, 2);
    }

    #[test]
    fn a_failed_migration_leaves_the_previous_schema() {
        let mut db = Connection::open_in_memory().unwrap();
        let first = "CREATE TABLE a (x INTEGER);";
        apply(&mut db, &[first]).unwrap();
        let broken = "CREATE TABLE b (x INTEGER); NOT SQL;";
        assert!(apply(&mut db, &[first, broken]).is_err());
        assert_eq!(pragma(&db, "user_version").unwrap(), 1);
        assert!(db.prepare("SELECT * FROM b").is_err());
    }

    #[test]
    fn newer_and_foreign_databases_are_rejected() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db).unwrap();
        db.pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(
            migrate(&mut db),
            Err(RepositoryError::NewerSchema { found: 99, .. })
        ));

        let mut foreign = Connection::open_in_memory().unwrap();
        foreign.execute_batch("CREATE TABLE other (x)").unwrap();
        assert!(matches!(
            migrate(&mut foreign),
            Err(RepositoryError::Corrupt(_))
        ));
    }
}
