//! SQLite implementation of the storage port.
#![forbid(unsafe_code)]

mod backup;
mod migrations;
mod records;
mod rows;

use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::NaiveDate;
use ritmo_app::{AnyRecord, PlanChange, Repository, RepositoryError};
use ritmo_core::{
    Capacity, DailyPlan, Estimate, FocusId, FocusSession, FocusState, InboxItem, InboxItemId,
    Revision, RoutineId, RoutineMark, RoutineRecord, Task, TaskId, Timestamp, WorkHours,
};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use rows::{RawItem, RawPlan, RawPlanItem, RawTask};

type Result<T> = std::result::Result<T, RepositoryError>;

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const CAPTURE_DRAFT: &str = "capture_draft";
const LAST_REVIEW: &str = "last_review";
const LAST_USE: &str = "last_meaningful_use";

pub(crate) fn storage_error(error: rusqlite::Error) -> RepositoryError {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    match error.sqlite_error_code() {
        Some(DatabaseCorrupt | NotADatabase) => RepositoryError::Corrupt(error.to_string()),
        _ => RepositoryError::Storage(Box::new(error)),
    }
}

/// Single connection to the local database. Meant to be owned by one thread.
pub struct SqliteRepository {
    connection: Connection,
    path: PathBuf,
}

impl SqliteRepository {
    /// Opens the database, creating it or migrating it if needed.
    /// The parent directory must exist.
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path).map_err(storage_error)?, path)
    }

    fn prepare(mut connection: Connection, path: &Path) -> Result<Self> {
        connection
            .busy_timeout(BUSY_TIMEOUT)
            .map_err(storage_error)?;
        // Before WAL, which writes to the file: a foreign database stays untouched.
        migrations::migrate(&mut connection)?;
        connection
            .execute_batch(
                "PRAGMA foreign_keys = ON;
                 PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = FULL;",
            )
            .map_err(storage_error)?;
        Ok(Self {
            connection,
            path: path.to_owned(),
        })
    }

    fn setting(&self, key: &str) -> Result<Option<String>> {
        self.connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()
            .map_err(storage_error)
    }

    fn date_setting(&self, key: &str) -> Result<Option<NaiveDate>> {
        self.setting(key)?
            .map(|text| text.parse())
            .transpose()
            .map_err(|e| RepositoryError::Corrupt(format!("{key}: {e}")))
    }

    fn set_setting(&mut self, key: &str, value: &str) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                [key, value],
            )
            .map_err(storage_error)
            .map(drop)
        })
    }

    fn write<T>(&mut self, work: impl FnOnce(&Transaction<'_>) -> Result<T>) -> Result<T> {
        // Dropping the transaction on an early return rolls it back.
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let value = work(&tx)?;
        tx.commit().map_err(storage_error)?;
        Ok(value)
    }
}

fn exactly_one(changed: usize) -> Result<()> {
    if changed == 1 {
        Ok(())
    } else {
        Err(RepositoryError::Conflict)
    }
}

fn insert_task(tx: &Transaction<'_>, task: &Task) -> Result<()> {
    let raw = RawTask::from(task);
    tx.execute(
        "INSERT INTO tasks (id, title, next_action, details, state, completed_at,
             estimate_minutes, due_date, due_timezone, created_at, updated_at, revision,
             important, not_before_date, not_before_timezone, waiting_for, due_time, project_id, remind_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
             ?18, ?19)",
        params![
            raw.id,
            raw.title,
            raw.next_action,
            raw.details,
            raw.state,
            raw.completed_at,
            raw.estimate_minutes,
            raw.due_date,
            raw.due_timezone,
            raw.created_at,
            raw.updated_at,
            raw.revision,
            raw.important,
            raw.not_before_date,
            raw.not_before_timezone,
            raw.waiting_for,
            raw.due_time,
            raw.project_id,
            raw.remind_at
        ],
    )
    .map_err(storage_error)
    .map(drop)
}

fn change_plan(tx: &Transaction<'_>, change: &PlanChange) -> Result<()> {
    let date = change.date.to_string();
    let stored: Option<Revision> = tx
        .query_row(
            "SELECT revision FROM daily_plans WHERE local_date = ?1",
            [&date],
            |row| row.get(0),
        )
        .optional()
        .map_err(storage_error)?;
    if stored != change.expected {
        return Err(RepositoryError::Conflict);
    }
    tx.execute(
        "DELETE FROM daily_plan_items WHERE local_date = ?1",
        [&date],
    )
    .map_err(storage_error)?;
    let Some(plan) = &change.plan else {
        return tx
            .execute("DELETE FROM daily_plans WHERE local_date = ?1", [&date])
            .map_err(storage_error)
            .map(drop);
    };
    let raw = RawPlan::from(plan);
    tx.execute(
        "INSERT INTO daily_plans
             (local_date, timezone, mode, capacity_minutes, updated_at, revision,
              work_start, work_end)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (local_date) DO UPDATE SET timezone = excluded.timezone,
             mode = excluded.mode, capacity_minutes = excluded.capacity_minutes,
             updated_at = excluded.updated_at, revision = excluded.revision,
             work_start = excluded.work_start, work_end = excluded.work_end",
        params![
            raw.local_date,
            raw.timezone,
            raw.mode,
            raw.capacity_minutes,
            raw.updated_at,
            raw.revision,
            raw.work_start,
            raw.work_end
        ],
    )
    .map_err(storage_error)?;
    for (position, item) in (0_i64..).zip(&plan.items) {
        let raw = RawPlanItem::from(item);
        tx.execute(
            "INSERT INTO daily_plan_items (local_date, task_id, position, state, manual)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![date, raw.task_id, position, raw.state, raw.manual],
        )
        .map_err(storage_error)?;
    }
    Ok(())
}

fn update_item(tx: &Transaction<'_>, item: &InboxItem, expected: Revision) -> Result<()> {
    let raw = RawItem::from(item);
    let changed = tx
        .execute(
            "UPDATE inbox_items SET raw_text = ?2, state = ?3, task_id = ?4,
                 updated_at = ?5, revision = ?6, event_id = ?8, note_id = ?9
             WHERE id = ?1 AND revision = ?7",
            params![
                raw.id,
                raw.raw_text,
                raw.state,
                raw.task_id,
                raw.updated_at,
                raw.revision,
                expected,
                raw.event_id,
                raw.note_id
            ],
        )
        .map_err(storage_error)?;
    exactly_one(changed)
}

/// Name of the state and when it ended.
fn session_state(session: &FocusSession) -> (&'static str, Option<i64>) {
    match session.state {
        FocusState::Running => ("running", None),
        FocusState::Paused { interrupted: false } => ("paused", None),
        FocusState::Paused { interrupted: true } => ("interrupted", None),
        FocusState::Ended { at } => ("ended", Some(at.timestamp_micros())),
    }
}

fn read_session(row: &rusqlite::Row<'_>) -> Result<FocusSession> {
    fn get<T: rusqlite::types::FromSql>(row: &rusqlite::Row<'_>, column: &str) -> Result<T> {
        row.get(column).map_err(storage_error)
    }
    let id: String = get(row, "id")?;
    let ended_at: Option<i64> = get(row, "ended_at")?;
    let state: String = get(row, "state")?;
    let state = match (state.as_str(), ended_at) {
        ("running", None) => FocusState::Running,
        ("paused", None) => FocusState::Paused { interrupted: false },
        ("interrupted", None) => FocusState::Paused { interrupted: true },
        ("ended", Some(at)) => FocusState::Ended {
            at: rows::instant(&id, at)?,
        },
        (other, _) => return Err(rows::corrupt(&id, format!("state {other}"))),
    };
    let task: Option<String> = get(row, "task_id")?;
    let planned: Option<u32> = get(row, "planned_minutes")?;
    Ok(FocusSession {
        id: FocusId::from_uuid(rows::uuid(&id)?),
        task: task
            .map(|task| rows::uuid(&task).map(TaskId::from_uuid))
            .transpose()?,
        planned: planned
            .map(Estimate::from_minutes)
            .transpose()
            .map_err(|e| rows::corrupt(&id, e))?,
        state,
        active_seconds: get(row, "active_seconds")?,
        started_at: rows::instant(&id, get(row, "started_at")?)?,
        last_seen: rows::instant(&id, get(row, "last_seen_at")?)?,
        revision: get(row, "revision")?,
    })
}

impl Repository for SqliteRepository {
    fn export(&self, path: &Path, now: Timestamp) -> Result<()> {
        self.write_export(path, now)
    }

    fn backup(&self, path: &Path) -> Result<()> {
        self.write_backup(path)
    }

    fn backup_of_day(&self, date: NaiveDate) -> Result<()> {
        self.write_backup_of_day(date)
    }

    fn restore(&mut self, source: &Path, now: Timestamp) -> Result<()> {
        self.restore_from(source, now)
    }

    fn inbox_items(&self) -> Result<Vec<InboxItem>> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT * FROM inbox_items ORDER BY created_at, id")
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], RawItem::read)
            .map_err(storage_error)?;
        rows.map(|row| row.map_err(storage_error)?.try_into())
            .collect()
    }

    fn inbox_item(&self, id: InboxItemId) -> Result<Option<InboxItem>> {
        self.connection
            .query_row(
                "SELECT * FROM inbox_items WHERE id = ?1",
                [id.to_string()],
                RawItem::read,
            )
            .optional()
            .map_err(storage_error)?
            .map(TryInto::try_into)
            .transpose()
    }

    fn insert_inbox_item(&mut self, item: &InboxItem) -> Result<()> {
        let raw = RawItem::from(item);
        self.write(|tx| {
            tx.execute(
                "INSERT INTO inbox_items
                     (id, raw_text, state, task_id, created_at, updated_at, revision, event_id,
                      note_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    raw.id,
                    raw.raw_text,
                    raw.state,
                    raw.task_id,
                    raw.created_at,
                    raw.updated_at,
                    raw.revision,
                    raw.event_id,
                    raw.note_id
                ],
            )
            .map_err(storage_error)
            .map(drop)
        })
    }

    fn update_inbox_item(&mut self, item: &InboxItem, expected: Revision) -> Result<()> {
        self.write(|tx| update_item(tx, item, expected))
    }

    fn tasks(&self) -> Result<Vec<Task>> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT * FROM tasks ORDER BY created_at, id")
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], RawTask::read)
            .map_err(storage_error)?;
        rows.map(|row| row.map_err(storage_error)?.try_into())
            .collect()
    }

    fn task(&self, id: TaskId) -> Result<Option<Task>> {
        self.connection
            .query_row(
                "SELECT * FROM tasks WHERE id = ?1",
                [id.to_string()],
                RawTask::read,
            )
            .optional()
            .map_err(storage_error)?
            .map(TryInto::try_into)
            .transpose()
    }

    fn insert_task(&mut self, task: &Task) -> Result<()> {
        self.write(|tx| insert_task(tx, task))
    }

    fn update_task(
        &mut self,
        task: &Task,
        expected: Revision,
        plan: Option<&PlanChange>,
    ) -> Result<()> {
        let raw = RawTask::from(task);
        self.write(|tx| {
            let changed = tx
                .execute(
                    "UPDATE tasks SET title = ?2, next_action = ?3, details = ?4, state = ?5,
                         completed_at = ?6, estimate_minutes = ?7, due_date = ?8,
                         due_timezone = ?9, updated_at = ?10, revision = ?11, important = ?13,
                         not_before_date = ?14, not_before_timezone = ?15, waiting_for = ?16,
                         due_time = ?17, project_id = ?18, remind_at = ?19
                     WHERE id = ?1 AND revision = ?12",
                    params![
                        raw.id,
                        raw.title,
                        raw.next_action,
                        raw.details,
                        raw.state,
                        raw.completed_at,
                        raw.estimate_minutes,
                        raw.due_date,
                        raw.due_timezone,
                        raw.updated_at,
                        raw.revision,
                        expected,
                        raw.important,
                        raw.not_before_date,
                        raw.not_before_timezone,
                        raw.waiting_for,
                        raw.due_time,
                        raw.project_id,
                        raw.remind_at
                    ],
                )
                .map_err(storage_error)?;
            exactly_one(changed)?;
            plan.map_or(Ok(()), |change| change_plan(tx, change))
        })
    }

    fn convert(&mut self, item: &InboxItem, expected: Revision, task: &Task) -> Result<()> {
        self.write(|tx| {
            insert_task(tx, task)?;
            update_item(tx, item, expected)
        })
    }

    fn revert_conversion(
        &mut self,
        item: &InboxItem,
        expected_item: Revision,
        task: TaskId,
        expected_task: Revision,
    ) -> Result<()> {
        self.write(|tx| {
            update_item(tx, item, expected_item)?;
            // Blocks of this task that were undone too must not hold it. One
            // still in the agenda means the task was used: leave it alone.
            tx.execute(
                "UPDATE calendar_events SET task_id = NULL WHERE task_id = ?1 AND archived",
                [task.to_string()],
            )
            .map_err(storage_error)?;
            let blocks: i64 = tx
                .query_row(
                    "SELECT count(*) FROM calendar_events WHERE task_id = ?1",
                    [task.to_string()],
                    |row| row.get(0),
                )
                .map_err(storage_error)?;
            if blocks > 0 {
                return Err(RepositoryError::Conflict);
            }
            let deleted = tx
                .execute(
                    "DELETE FROM tasks WHERE id = ?1 AND revision = ?2",
                    params![task.to_string(), expected_task],
                )
                .map_err(storage_error)?;
            exactly_one(deleted)
        })
    }

    fn convert_to_record(
        &mut self,
        item: &InboxItem,
        expected: Revision,
        record: &AnyRecord,
    ) -> Result<()> {
        self.write(|tx| {
            records::insert_any(tx, record)?;
            update_item(tx, item, expected)
        })
    }

    fn revert_to_item(
        &mut self,
        item: &InboxItem,
        expected_item: Revision,
        record: &AnyRecord,
    ) -> Result<()> {
        self.write(|tx| {
            update_item(tx, item, expected_item)?;
            records::delete_any(tx, record)
        })
    }

    fn routine_records(&self, from: NaiveDate) -> Result<Vec<RoutineRecord>> {
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT routine_id, local_date, state, recorded_at FROM routine_records
                 WHERE local_date >= ?1 ORDER BY local_date, routine_id",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map([from.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })
            .map_err(storage_error)?;
        rows.map(|row| {
            let (id, date, state, recorded_at) = row.map_err(storage_error)?;
            Ok(RoutineRecord {
                routine: RoutineId::from_uuid(rows::uuid(&id)?),
                date: rows::date(&id, &date)?,
                mark: match state.as_str() {
                    "done" => RoutineMark::Done,
                    "skipped" => RoutineMark::Skipped,
                    other => return Err(rows::corrupt(&id, format!("state {other}"))),
                },
                recorded_at: rows::instant(&id, recorded_at)?,
            })
        })
        .collect()
    }

    fn change_routine_record(
        &mut self,
        routine: RoutineId,
        date: NaiveDate,
        expected: Option<RoutineMark>,
        new: Option<&RoutineRecord>,
    ) -> Result<()> {
        let name = |mark| match mark {
            RoutineMark::Done => "done",
            RoutineMark::Skipped => "skipped",
        };
        let (id, date) = (routine.to_string(), date.to_string());
        self.write(|tx| {
            let stored: Option<String> = tx
                .query_row(
                    "SELECT state FROM routine_records WHERE routine_id = ?1 AND local_date = ?2",
                    params![id, date],
                    |row| row.get(0),
                )
                .optional()
                .map_err(storage_error)?;
            if stored.as_deref() != expected.map(name) {
                return Err(RepositoryError::Conflict);
            }
            let changed = match new {
                Some(record) => tx.execute(
                    "INSERT OR REPLACE INTO routine_records
                         (routine_id, local_date, state, recorded_at)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        id,
                        date,
                        name(record.mark),
                        record.recorded_at.timestamp_micros()
                    ],
                ),
                None => tx.execute(
                    "DELETE FROM routine_records WHERE routine_id = ?1 AND local_date = ?2",
                    params![id, date],
                ),
            };
            exactly_one(changed.map_err(storage_error)?)
        })
    }

    fn plan(&self, date: NaiveDate) -> Result<Option<DailyPlan>> {
        let key = date.to_string();
        let plan = self
            .connection
            .query_row(
                "SELECT * FROM daily_plans WHERE local_date = ?1",
                [&key],
                RawPlan::read,
            )
            .optional()
            .map_err(storage_error)?;
        let Some(plan) = plan else { return Ok(None) };
        let mut statement = self
            .connection
            .prepare_cached(
                "SELECT * FROM daily_plan_items WHERE local_date = ?1 ORDER BY position",
            )
            .map_err(storage_error)?;
        let items = statement
            .query_map([&key], RawPlanItem::read)
            .and_then(Iterator::collect)
            .map_err(storage_error)?;
        plan.with_items(items).map(Some)
    }

    fn change_plan(&mut self, change: &PlanChange) -> Result<()> {
        self.write(|tx| change_plan(tx, change))
    }

    fn last_settings(&self) -> Result<Option<(Capacity, Option<WorkHours>)>> {
        self.connection
            .query_row(
                "SELECT * FROM daily_plans ORDER BY local_date DESC LIMIT 1",
                [],
                RawPlan::read,
            )
            .optional()
            .map_err(storage_error)?
            .map(|plan| Ok((plan.capacity()?, plan.hours()?)))
            .transpose()
    }

    fn last_use(&self) -> Result<Option<NaiveDate>> {
        self.date_setting(LAST_USE)
    }

    fn last_review(&self) -> Result<Option<NaiveDate>> {
        self.date_setting(LAST_REVIEW)
    }

    fn set_last_review(&mut self, date: NaiveDate) -> Result<()> {
        self.set_setting(LAST_REVIEW, &date.to_string())
    }

    fn open_session(&self) -> Result<Option<FocusSession>> {
        self.connection
            .query_row(
                "SELECT * FROM focus_sessions WHERE state <> 'ended'",
                [],
                |row| Ok(read_session(row)),
            )
            .optional()
            .map_err(storage_error)?
            .transpose()
    }

    fn insert_session(&mut self, session: &FocusSession) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "INSERT INTO focus_sessions
                     (id, task_id, planned_minutes, state, active_seconds, started_at,
                      last_seen_at, ended_at, revision)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    session.id.to_string(),
                    session.task.map(|id| id.to_string()),
                    session.planned.map(|time| time.minutes()),
                    session_state(session).0,
                    session.active_seconds,
                    session.started_at.timestamp_micros(),
                    session.last_seen.timestamp_micros(),
                    session_state(session).1,
                    session.revision,
                ],
            )
            .map_err(storage_error)
            .map(drop)
        })
    }

    /// Its task and its plan never change.
    fn update_session(&mut self, session: &FocusSession, expected: Revision) -> Result<()> {
        self.write(|tx| {
            let (state, ended_at) = session_state(session);
            let changed = tx.execute(
                "UPDATE focus_sessions
                 SET state = ?2, active_seconds = ?3, last_seen_at = ?4, ended_at = ?5,
                     revision = ?6
                 WHERE id = ?1 AND revision = ?7",
                params![
                    session.id.to_string(),
                    state,
                    session.active_seconds,
                    session.last_seen.timestamp_micros(),
                    ended_at,
                    session.revision,
                    expected,
                ],
            );
            exactly_one(changed.map_err(storage_error)?)
        })
    }

    fn set_last_use(&mut self, date: NaiveDate) -> Result<()> {
        self.set_setting(LAST_USE, &date.to_string())
    }

    fn capture_draft(&self) -> Result<String> {
        Ok(self.setting(CAPTURE_DRAFT)?.unwrap_or_default())
    }

    fn set_capture_draft(&mut self, text: &str) -> Result<()> {
        self.set_setting(CAPTURE_DRAFT, text)
    }
}
