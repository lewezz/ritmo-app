//! Conversion between table rows and domain types.

use chrono::{DateTime, NaiveDate, NaiveTime};
use chrono_tz::Tz;
use ritmo_app::RepositoryError;
use ritmo_core::{
    Capacity, CapturedText, DailyPlan, Due, Estimate, EventId, InboxItem, InboxItemId, InboxState,
    LocalDay, NoteId, PlanItem, PlanItemState, PlanMode, ProjectId, Task, TaskDraft, TaskId,
    TaskState, Timestamp, Title, WorkHours,
};
use rusqlite::Row;
use uuid::Uuid;

type Result<T> = std::result::Result<T, RepositoryError>;

pub(crate) fn corrupt(id: &str, what: impl std::fmt::Display) -> RepositoryError {
    RepositoryError::Corrupt(format!("record {id}: {what}"))
}

pub(crate) fn clock_time(id: &str, text: &str) -> Result<NaiveTime> {
    let time = text.parse::<NaiveTime>();
    time.map_err(|e| corrupt(id, format!("time {text}: {e}")))
}

pub(crate) fn uuid(id: &str) -> Result<Uuid> {
    Uuid::parse_str(id).map_err(|e| corrupt(id, e))
}

pub(crate) fn instant(id: &str, micros: i64) -> Result<Timestamp> {
    DateTime::from_timestamp_micros(micros).ok_or_else(|| corrupt(id, "instant out of range"))
}

pub(crate) fn date(id: &str, text: &str) -> Result<NaiveDate> {
    text.parse()
        .map_err(|e| corrupt(id, format!("date {text}: {e}")))
}

pub(crate) fn timezone(id: &str, name: &str) -> Result<Tz> {
    name.parse()
        .map_err(|e| corrupt(id, format!("time zone {name}: {e}")))
}

fn local_day(id: &str, day: &Option<String>, zone: &Option<String>) -> Result<Option<LocalDay>> {
    match (day, zone) {
        (Some(day), Some(zone)) => Ok(Some(LocalDay {
            date: date(id, day)?,
            timezone: timezone(id, zone)?,
        })),
        _ => Ok(None),
    }
}

pub(crate) struct RawItem {
    pub id: String,
    pub raw_text: String,
    pub state: String,
    pub task_id: Option<String>,
    pub event_id: Option<String>,
    pub note_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub revision: u32,
}

impl RawItem {
    pub fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            raw_text: row.get("raw_text")?,
            state: row.get("state")?,
            task_id: row.get("task_id")?,
            event_id: row.get("event_id")?,
            note_id: row.get("note_id")?,
            created_at: row.get("created_at")?,
            updated_at: row.get("updated_at")?,
            revision: row.get("revision")?,
        })
    }
}

impl From<&InboxItem> for RawItem {
    fn from(item: &InboxItem) -> Self {
        let (mut task_id, mut event_id, mut note_id) = (None, None, None);
        let state = match item.state {
            InboxState::Pending => "pending",
            InboxState::Archived => "archived",
            InboxState::ConvertedToTask(id) => {
                task_id = Some(id.to_string());
                "processed"
            }
            InboxState::ConvertedToEvent(id) => {
                event_id = Some(id.to_string());
                "processed"
            }
            InboxState::ConvertedToNote(id) => {
                note_id = Some(id.to_string());
                "processed"
            }
        };
        Self {
            id: item.id.to_string(),
            raw_text: item.text.as_str().to_owned(),
            state: state.to_owned(),
            task_id,
            event_id,
            note_id,
            created_at: item.created_at.timestamp_micros(),
            updated_at: item.updated_at.timestamp_micros(),
            revision: item.revision,
        }
    }
}

impl TryFrom<RawItem> for InboxItem {
    type Error = RepositoryError;

    fn try_from(raw: RawItem) -> Result<Self> {
        let id = raw.id.as_str();
        let state = match (
            raw.state.as_str(),
            &raw.task_id,
            &raw.event_id,
            &raw.note_id,
        ) {
            ("pending", None, None, None) => InboxState::Pending,
            ("processed", Some(task), None, None) => {
                InboxState::ConvertedToTask(TaskId::from_uuid(uuid(task)?))
            }
            ("processed", None, None, Some(note)) => {
                InboxState::ConvertedToNote(NoteId::from_uuid(uuid(note)?))
            }
            ("processed", None, Some(event), None) => {
                InboxState::ConvertedToEvent(EventId::from_uuid(uuid(event)?))
            }
            ("archived", None, None, None) => InboxState::Archived,
            (other, ..) => return Err(corrupt(id, format!("state {other}"))),
        };
        Ok(Self {
            id: InboxItemId::from_uuid(uuid(id)?),
            state,
            created_at: instant(id, raw.created_at)?,
            updated_at: instant(id, raw.updated_at)?,
            revision: raw.revision,
            text: CapturedText::new(raw.raw_text).map_err(|e| corrupt(&raw.id, e))?,
        })
    }
}

pub(crate) struct RawTask {
    pub id: String,
    pub title: String,
    pub next_action: Option<String>,
    pub details: String,
    pub state: String,
    pub completed_at: Option<i64>,
    pub estimate_minutes: Option<u32>,
    pub due_date: Option<String>,
    pub due_timezone: Option<String>,
    pub due_time: Option<String>,
    pub important: bool,
    pub not_before_date: Option<String>,
    pub not_before_timezone: Option<String>,
    pub waiting_for: Option<String>,
    pub project_id: Option<String>,
    pub remind_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub revision: u32,
}

impl RawTask {
    pub fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            title: row.get("title")?,
            next_action: row.get("next_action")?,
            details: row.get("details")?,
            state: row.get("state")?,
            completed_at: row.get("completed_at")?,
            estimate_minutes: row.get("estimate_minutes")?,
            due_date: row.get("due_date")?,
            due_timezone: row.get("due_timezone")?,
            due_time: row.get("due_time")?,
            important: row.get("important")?,
            not_before_date: row.get("not_before_date")?,
            not_before_timezone: row.get("not_before_timezone")?,
            waiting_for: row.get("waiting_for")?,
            project_id: row.get("project_id")?,
            remind_at: row.get("remind_at")?,
            created_at: row.get("created_at")?,
            updated_at: row.get("updated_at")?,
            revision: row.get("revision")?,
        })
    }
}

impl From<&Task> for RawTask {
    fn from(task: &Task) -> Self {
        let (state, completed_at) = match task.state {
            TaskState::Open => ("open", None),
            TaskState::Completed { at } => ("completed", Some(at)),
            TaskState::Archived { completed_at } => ("archived", completed_at),
        };
        let content = &task.content;
        Self {
            id: task.id.to_string(),
            title: content.title.as_str().to_owned(),
            next_action: content.next_action.clone(),
            details: content.details.clone(),
            state: state.to_owned(),
            completed_at: completed_at.map(|at| at.timestamp_micros()),
            estimate_minutes: content.estimate.map(|e| e.minutes().into()),
            due_date: content.due.map(|due| due.day.date.to_string()),
            due_timezone: content.due.map(|due| due.day.timezone.name().to_owned()),
            due_time: content.due.and_then(|due| due.time).map(|t| t.to_string()),
            important: content.important,
            not_before_date: content.not_before.map(|day| day.date.to_string()),
            not_before_timezone: content.not_before.map(|day| day.timezone.name().to_owned()),
            waiting_for: content.waiting_for.clone(),
            project_id: content.project.map(|id| id.to_string()),
            remind_at: content.remind_at.map(|at| at.timestamp_micros()),
            created_at: task.created_at.timestamp_micros(),
            updated_at: task.updated_at.timestamp_micros(),
            revision: task.revision,
        }
    }
}

impl TryFrom<RawTask> for Task {
    type Error = RepositoryError;

    fn try_from(raw: RawTask) -> Result<Self> {
        let id = raw.id.as_str();
        let completed_at = raw.completed_at.map(|at| instant(id, at)).transpose()?;
        let state = match (raw.state.as_str(), completed_at) {
            ("open", None) => TaskState::Open,
            ("completed", Some(at)) => TaskState::Completed { at },
            ("archived", completed_at) => TaskState::Archived { completed_at },
            (other, _) => return Err(corrupt(id, format!("state {other}"))),
        };
        let time = raw.due_time.as_deref().map(|time| clock_time(id, time));
        let time = time.transpose()?;
        let due = local_day(id, &raw.due_date, &raw.due_timezone)?.map(|day| Due { day, time });
        let not_before = local_day(id, &raw.not_before_date, &raw.not_before_timezone)?;
        let project = raw.project_id.as_deref().map(uuid).transpose()?;
        let project = project.map(ProjectId::from_uuid);
        let estimate = raw
            .estimate_minutes
            .map(Estimate::from_minutes)
            .transpose()
            .map_err(|e| corrupt(id, e))?;
        Ok(Self {
            id: TaskId::from_uuid(uuid(id)?),
            state,
            created_at: instant(id, raw.created_at)?,
            updated_at: instant(id, raw.updated_at)?,
            revision: raw.revision,
            content: TaskDraft {
                title: Title::new(&raw.title).map_err(|e| corrupt(id, e))?,
                estimate,
                due,
                not_before,
                important: raw.important,
                waiting_for: raw.waiting_for,
                project,
                remind_at: raw.remind_at.map(|at| instant(id, at)).transpose()?,
                next_action: raw.next_action,
                details: raw.details,
            },
        })
    }
}

pub(crate) struct RawPlan {
    pub local_date: String,
    pub timezone: String,
    pub mode: String,
    pub capacity_minutes: u32,
    pub work_start: Option<u32>,
    pub work_end: Option<u32>,
    pub updated_at: i64,
    pub revision: u32,
}

impl RawPlan {
    pub fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            local_date: row.get("local_date")?,
            timezone: row.get("timezone")?,
            mode: row.get("mode")?,
            capacity_minutes: row.get("capacity_minutes")?,
            work_start: row.get("work_start")?,
            work_end: row.get("work_end")?,
            updated_at: row.get("updated_at")?,
            revision: row.get("revision")?,
        })
    }

    pub fn hours(&self) -> Result<Option<WorkHours>> {
        self.work_start
            .zip(self.work_end)
            .map(|(start, end)| WorkHours::new(start, end))
            .transpose()
            .map_err(|e| corrupt(&self.local_date, e))
    }

    pub fn capacity(&self) -> Result<Capacity> {
        Capacity::from_minutes(self.capacity_minutes).map_err(|e| corrupt(&self.local_date, e))
    }

    pub fn with_items(self, items: Vec<RawPlanItem>) -> Result<DailyPlan> {
        let id = self.local_date.as_str();
        Ok(DailyPlan {
            date: date(id, id)?,
            timezone: timezone(id, &self.timezone)?,
            mode: match self.mode.as_str() {
                "normal" => PlanMode::Normal,
                "minimal" => PlanMode::Minimal,
                other => return Err(corrupt(id, format!("mode {other}"))),
            },
            capacity: self.capacity()?,
            hours: self.hours()?,
            items: items
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_>>()?,
            updated_at: instant(id, self.updated_at)?,
            revision: self.revision,
        })
    }
}

impl From<&DailyPlan> for RawPlan {
    fn from(plan: &DailyPlan) -> Self {
        let mode = match plan.mode {
            PlanMode::Normal => "normal",
            PlanMode::Minimal => "minimal",
        };
        Self {
            local_date: plan.date.to_string(),
            timezone: plan.timezone.name().to_owned(),
            mode: mode.to_owned(),
            capacity_minutes: plan.capacity.minutes().into(),
            work_start: plan.hours.map(|hours| hours.start().into()),
            work_end: plan.hours.map(|hours| hours.end().into()),
            updated_at: plan.updated_at.timestamp_micros(),
            revision: plan.revision,
        }
    }
}

pub(crate) struct RawPlanItem {
    pub task_id: String,
    pub state: String,
    pub manual: bool,
}

impl RawPlanItem {
    pub fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            task_id: row.get("task_id")?,
            state: row.get("state")?,
            manual: row.get("manual")?,
        })
    }
}

impl From<&PlanItem> for RawPlanItem {
    fn from(item: &PlanItem) -> Self {
        let state = match item.state {
            PlanItemState::Selected => "selected",
            PlanItemState::Done => "done",
            PlanItemState::Removed => "removed",
        };
        Self {
            task_id: item.task.to_string(),
            state: state.to_owned(),
            manual: item.manual,
        }
    }
}

impl TryFrom<RawPlanItem> for PlanItem {
    type Error = RepositoryError;

    fn try_from(raw: RawPlanItem) -> Result<Self> {
        let id = raw.task_id.as_str();
        Ok(Self {
            task: TaskId::from_uuid(uuid(id)?),
            state: match raw.state.as_str() {
                "selected" => PlanItemState::Selected,
                "done" => PlanItemState::Done,
                "removed" => PlanItemState::Removed,
                other => return Err(corrupt(id, format!("plan state {other}"))),
            },
            manual: raw.manual,
        })
    }
}
