//! Storage shared by every kind of [`Record`]: each one only says its table
//! and its own columns.

use chrono::NaiveDate;
use ritmo_app::{AnyRecord, Records};
use ritmo_core::{
    CapturedText, EventDraft, EventId, EventKind, Every, NoteDraft, NoteId, ProjectDraft,
    ProjectId, ProjectState, Record, Repeat, Revision, RoutineDraft, RoutineId, TaskId, TimeSpan,
    Title, Weekdays,
};
use rusqlite::types::Value;
use rusqlite::{OptionalExtension, Row, Transaction, params, params_from_iter};
use uuid::Uuid;

use crate::rows::{clock_time, corrupt, instant, timezone, uuid};
use crate::{Result, SqliteRepository, exactly_one, storage_error};

/// Columns of every table of records, after their own ones.
const COMMON: [&str; 4] = ["archived", "created_at", "updated_at", "revision"];

pub(crate) trait Content: Sized {
    const TABLE: &'static str;
    const COLUMNS: &'static [&'static str];
    const ORDER: &'static str = "created_at, id";

    /// In the order of `COLUMNS`.
    fn values(&self) -> Vec<Value>;
    fn read(id: &str, row: &Row<'_>) -> Result<Self>;
}

fn text(value: Option<impl ToString>) -> Value {
    value.map_or(Value::Null, |value| Value::Text(value.to_string()))
}

fn get<T: rusqlite::types::FromSql>(row: &Row<'_>, column: &str) -> Result<T> {
    row.get(column).map_err(storage_error)
}

fn reference<I: From<Uuid>>(row: &Row<'_>, column: &str) -> Result<Option<I>> {
    let id: Option<String> = get(row, column)?;
    id.map(|id| uuid(&id).map(I::from)).transpose()
}

fn title(id: &str, row: &Row<'_>) -> Result<Title> {
    Title::new(&get::<String>(row, "title")?).map_err(|e| corrupt(id, e))
}

impl Content for EventDraft {
    const TABLE: &'static str = "calendar_events";
    const COLUMNS: &'static [&'static str] = &[
        "title",
        "starts_at",
        "ends_at",
        "timezone",
        "kind",
        "task_id",
        "details",
        "remind_minutes",
        "repeat_days",
        "repeat_until",
        "skipped_dates",
    ];
    const ORDER: &'static str = "starts_at, ends_at, id";

    fn values(&self) -> Vec<Value> {
        let (kind, task) = match self.kind {
            EventKind::Fixed => ("fixed", None),
            EventKind::Planned(task) => ("planned", task),
        };
        let repeat = self.repeat.as_ref();
        let skipped = repeat.map_or(&[][..], |r| &r.skipped);
        let skipped: Vec<String> = skipped.iter().map(NaiveDate::to_string).collect();
        vec![
            text(Some(self.title.as_str())),
            Value::Integer(self.span.start().timestamp_micros()),
            Value::Integer(self.span.end().timestamp_micros()),
            text(Some(self.timezone.name())),
            text(Some(kind)),
            text(task),
            text(Some(&self.details)),
            self.remind_minutes
                .map_or(Value::Null, |minutes| Value::Integer(minutes.into())),
            repeat.map_or(Value::Null, |r| Value::Integer(r.every.days().into())),
            text(repeat.and_then(|r| r.until)),
            text((!skipped.is_empty()).then(|| skipped.join(","))),
        ]
    }

    fn read(id: &str, row: &Row<'_>) -> Result<Self> {
        let task: Option<TaskId> = reference(row, "task_id")?;
        let kind: String = get(row, "kind")?;
        let start = instant(id, get(row, "starts_at")?)?;
        let end = instant(id, get(row, "ends_at")?)?;
        Ok(Self {
            title: title(id, row)?,
            span: TimeSpan::new(start, end).map_err(|e| corrupt(id, e))?,
            timezone: timezone(id, &get::<String>(row, "timezone")?)?,
            kind: match (kind.as_str(), task) {
                ("fixed", None) => EventKind::Fixed,
                ("planned", task) => EventKind::Planned(task),
                (other, _) => return Err(corrupt(id, format!("kind {other}"))),
            },
            details: get(row, "details")?,
            remind_minutes: get(row, "remind_minutes")?,
            repeat: read_repeat(id, row)?,
        })
    }
}

fn read_repeat(id: &str, row: &Row<'_>) -> Result<Option<Repeat>> {
    let Some(days) = get::<Option<u16>>(row, "repeat_days")? else {
        return Ok(None);
    };
    let every = Every::ALL.into_iter().find(|every| every.days() == days);
    let date = |text: &str| text.parse::<NaiveDate>().map_err(|e| corrupt(id, e));
    let until: Option<String> = get(row, "repeat_until")?;
    let skipped: Option<String> = get(row, "skipped_dates")?;
    let skipped = skipped.iter().flat_map(|dates| dates.split(','));
    Ok(Some(Repeat {
        every: every.ok_or_else(|| corrupt(id, format!("repeat every {days}")))?,
        until: until.as_deref().map(date).transpose()?,
        skipped: skipped.map(date).collect::<Result<_>>()?,
    }))
}

impl Content for NoteDraft {
    const TABLE: &'static str = "notes";
    const COLUMNS: &'static [&'static str] = &["title", "body", "project_id"];

    fn values(&self) -> Vec<Value> {
        vec![
            text(self.title.as_ref().map(Title::as_str)),
            text(Some(self.body.as_str())),
            text(self.project),
        ]
    }

    fn read(id: &str, row: &Row<'_>) -> Result<Self> {
        let title: Option<String> = get(row, "title")?;
        let title = title.map(|title| Title::new(&title)).transpose();
        Ok(Self {
            title: title.map_err(|e| corrupt(id, e))?,
            body: CapturedText::new(get::<String>(row, "body")?).map_err(|e| corrupt(id, e))?,
            project: reference(row, "project_id")?,
        })
    }
}

impl Content for ProjectDraft {
    const TABLE: &'static str = "projects";
    const COLUMNS: &'static [&'static str] = &["title", "outcome", "state"];

    fn values(&self) -> Vec<Value> {
        let state = match self.state {
            ProjectState::Active => "active",
            ProjectState::OnHold => "on_hold",
            ProjectState::Completed => "completed",
        };
        vec![
            text(Some(self.title.as_str())),
            text(self.outcome.as_ref()),
            text(Some(state)),
        ]
    }

    fn read(id: &str, row: &Row<'_>) -> Result<Self> {
        Ok(Self {
            title: title(id, row)?,
            outcome: get(row, "outcome")?,
            state: match get::<String>(row, "state")?.as_str() {
                "active" => ProjectState::Active,
                "on_hold" => ProjectState::OnHold,
                "completed" => ProjectState::Completed,
                other => return Err(corrupt(id, format!("state {other}"))),
            },
        })
    }
}

impl Content for RoutineDraft {
    const TABLE: &'static str = "routines";
    const COLUMNS: &'static [&'static str] = &[
        "cue_text",
        "action_text",
        "minimum_text",
        "weekdays",
        "local_time",
        "remind",
        "active",
    ];

    fn values(&self) -> Vec<Value> {
        vec![
            text(Some(self.cue.as_str())),
            text(Some(self.action.as_str())),
            text(self.minimum.as_ref()),
            Value::Integer(self.weekdays.bits().into()),
            text(self.time),
            Value::Integer(self.remind.into()),
            Value::Integer(self.active.into()),
        ]
    }

    fn read(id: &str, row: &Row<'_>) -> Result<Self> {
        let title = |column| {
            let text: String = get(row, column)?;
            Title::new(&text).map_err(|e| corrupt(id, e))
        };
        let time: Option<String> = get(row, "local_time")?;
        Ok(Self {
            cue: title("cue_text")?,
            action: title("action_text")?,
            minimum: get(row, "minimum_text")?,
            weekdays: Weekdays::from_bits(get(row, "weekdays")?).map_err(|e| corrupt(id, e))?,
            time: time.map(|time| clock_time(id, &time)).transpose()?,
            remind: get(row, "remind")?,
            active: get(row, "active")?,
        })
    }
}

fn read<I: From<Uuid>, D: Content>(row: &Row<'_>) -> Result<Record<I, D>> {
    let id: String = get(row, "id")?;
    Ok(Record {
        id: uuid(&id)?.into(),
        content: D::read(&id, row)?,
        archived: get(row, "archived")?,
        created_at: instant(&id, get(row, "created_at")?)?,
        updated_at: instant(&id, get(row, "updated_at")?)?,
        revision: get(row, "revision")?,
    })
}

/// Id, own columns and common ones, in the order both statements use.
fn values<I: ToString, D: Content>(record: &Record<I, D>) -> Vec<Value> {
    let mut values = vec![text(Some(record.id.to_string()))];
    values.extend(record.content.values());
    values.extend([
        Value::Integer(record.archived.into()),
        Value::Integer(record.created_at.timestamp_micros()),
        Value::Integer(record.updated_at.timestamp_micros()),
        Value::Integer(record.revision.into()),
    ]);
    values
}

fn insert<I: ToString, D: Content>(tx: &Transaction<'_>, record: &Record<I, D>) -> Result<()> {
    let columns = [&["id"], D::COLUMNS, &COMMON].concat();
    let marks: Vec<String> = (1..=columns.len()).map(|n| format!("?{n}")).collect();
    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({})",
        D::TABLE,
        columns.join(", "),
        marks.join(", ")
    );
    tx.execute(&sql, params_from_iter(values(record)))
        .map_err(storage_error)
        .map(drop)
}

fn update<I: ToString, D: Content>(
    tx: &Transaction<'_>,
    record: &Record<I, D>,
    expected: Revision,
) -> Result<()> {
    let columns = [D::COLUMNS, &COMMON].concat();
    let changes: Vec<String> = (2..)
        .zip(&columns)
        .map(|(n, column)| format!("{column} = ?{n}"))
        .collect();
    let sql = format!(
        "UPDATE {} SET {} WHERE id = ?1 AND revision = ?{}",
        D::TABLE,
        changes.join(", "),
        columns.len() + 2
    );
    let mut values = values(record);
    values.push(Value::Integer(expected.into()));
    let changed = tx.execute(&sql, params_from_iter(values));
    exactly_one(changed.map_err(storage_error)?)
}

impl<I, D> Records<I, D> for SqliteRepository
where
    I: Copy + ToString + From<Uuid>,
    D: Content,
{
    fn all(&self) -> Result<Vec<Record<I, D>>> {
        let sql = format!("SELECT * FROM {} ORDER BY {}", D::TABLE, D::ORDER);
        let mut statement = self
            .connection
            .prepare_cached(&sql)
            .map_err(storage_error)?;
        let mut rows = statement.query([]).map_err(storage_error)?;
        let mut records = Vec::new();
        while let Some(row) = rows.next().map_err(storage_error)? {
            records.push(read(row)?);
        }
        Ok(records)
    }

    fn get(&self, id: I) -> Result<Option<Record<I, D>>> {
        let sql = format!("SELECT * FROM {} WHERE id = ?1", D::TABLE);
        self.connection
            .query_row(&sql, [id.to_string()], |row| Ok(read(row)))
            .optional()
            .map_err(storage_error)?
            .transpose()
    }

    fn insert(&mut self, record: &Record<I, D>) -> Result<()> {
        self.write(|tx| insert(tx, record))
    }

    fn update(&mut self, record: &Record<I, D>, expected: Revision) -> Result<()> {
        self.write(|tx| update(tx, record, expected))
    }
}

pub(crate) fn insert_any(tx: &Transaction<'_>, record: &AnyRecord) -> Result<()> {
    match record {
        AnyRecord::Event(event) => insert(tx, event),
        AnyRecord::Note(note) => insert(tx, note),
        AnyRecord::Project(project) => insert(tx, project),
        AnyRecord::Routine(routine) => insert(tx, routine),
    }
}

/// Only if it is still at the revision of `record`.
pub(crate) fn delete_any(tx: &Transaction<'_>, record: &AnyRecord) -> Result<()> {
    let (table, id, revision) = match record {
        AnyRecord::Event(r) => (EventDraft::TABLE, EventId::to_string(&r.id), r.revision),
        AnyRecord::Note(r) => (NoteDraft::TABLE, NoteId::to_string(&r.id), r.revision),
        AnyRecord::Project(r) => (ProjectDraft::TABLE, ProjectId::to_string(&r.id), r.revision),
        AnyRecord::Routine(r) => (RoutineDraft::TABLE, RoutineId::to_string(&r.id), r.revision),
    };
    let sql = format!("DELETE FROM {table} WHERE id = ?1 AND revision = ?2");
    let deleted = tx.execute(&sql, params![id, revision]);
    exactly_one(deleted.map_err(storage_error)?)
}
