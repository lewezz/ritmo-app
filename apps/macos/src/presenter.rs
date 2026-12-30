//! Decides what each screen shows. Pure: no AppKit types, so it is unit tested.

use std::collections::HashSet;

use chrono::{Duration, NaiveDate, Weekday};
use ritmo_app::Snapshot;
use ritmo_core::{
    CalendarEvent, DailyPlan, Due, EventId, EventKind, FocusSession, FocusState, InboxItem,
    InboxItemId, InboxState, LeftOut, Note, NoteId, PROVISIONAL_MINUTES, PlanItemState, Project,
    ProjectId, ProjectState, Query, Rank, ReminderInput, ReminderSubject, Routine, RoutineId,
    RoutineMark, RoutineRecord, Suggestion, Task, TaskId, TaskState, TimeSpan, Timestamp, Title,
    Weekdays, local_instant, reminders,
};

use crate::notifications::Notice;
use crate::strings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Today,
    Inbox,
    Tasks,
    Agenda,
    Projects,
    Notes,
    Routines,
    Review,
    Search,
}

impl Section {
    pub const ALL: [Section; 9] = [
        Section::Today,
        Section::Inbox,
        Section::Tasks,
        Section::Agenda,
        Section::Projects,
        Section::Notes,
        Section::Routines,
        Section::Review,
        Section::Search,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::Today => strings::TODAY,
            Section::Inbox => strings::INBOX,
            Section::Tasks => strings::TASKS,
            Section::Agenda => strings::AGENDA,
            Section::Projects => strings::PROJECTS,
            Section::Notes => strings::NOTES,
            Section::Routines => strings::ROUTINES,
            Section::Review => strings::REVIEW,
            Section::Search => strings::SEARCH,
        }
    }

    /// SF Symbol of the sidebar.
    pub fn symbol(self) -> &'static str {
        match self {
            Section::Today => "sun.max",
            Section::Inbox => "tray",
            Section::Tasks => "checklist",
            Section::Agenda => "calendar",
            Section::Projects => "folder",
            Section::Notes => "note.text",
            Section::Routines => "repeat",
            Section::Review => "checklist.checked",
            Section::Search => "magnifyingglass",
        }
    }

    pub fn filters(self) -> &'static [&'static str] {
        match self {
            Section::Today => &[],
            Section::Inbox => &[strings::PENDING, strings::ARCHIVED],
            Section::Tasks => &[strings::OPEN, strings::COMPLETED, strings::ARCHIVED],
            Section::Agenda => &[strings::DAY, strings::WEEK, strings::ARCHIVED],
            Section::Projects => &[
                strings::ACTIVE,
                strings::ON_HOLD,
                strings::COMPLETED,
                strings::ARCHIVED,
            ],
            Section::Notes => &[strings::ACTIVE, strings::ARCHIVED],
            Section::Review | Section::Search => &[],
            Section::Routines => &[strings::ACTIVE, strings::PAUSED, strings::ARCHIVED],
        }
    }
}

/// What the user is looking at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View<'a> {
    pub section: Section,
    /// Index in [`Section::filters`].
    pub filter: usize,
    /// First date of the agenda; `None` is the current one.
    pub day: Option<NaiveDate>,
    /// Project shown instead of the list of projects.
    pub project: Option<ProjectId>,
    /// Why the reminders the user asked for will not arrive.
    pub notice: Option<&'static str>,
    /// Text of the search field.
    pub query: &'a str,
}

/// Dates each filter of the agenda shows at once. Zero if it has no dates.
pub fn agenda_step(filter: usize) -> i64 {
    match filter {
        0 => 1,
        1 => 7,
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowId {
    Note(NoteId),
    Project(ProjectId),
    Routine(RoutineId),
    Event(EventId),
    /// One of the times of an appointment that repeats.
    EventOn(EventId, NaiveDate),
    Item(InboxItemId),
    Task(TaskId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// `None` for a heading, which cannot be selected.
    pub id: Option<RowId>,
    pub title: String,
    pub subtitle: String,
    pub actions: &'static [Action],
}

impl Row {
    fn heading(title: impl Into<String>) -> Self {
        Self {
            id: None,
            title: title.into(),
            subtitle: String::new(),
            actions: &[],
        }
    }
}

/// What can be done with the selected row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Convert,
    ConvertEvent,
    ConvertNote,
    Open,
    Skip,
    Start,
    StartTimed,
    Complete,
    Reopen,
    Edit,
    Archive,
    Unarchive,
    AddToday,
    RemoveToday,
    MoveUp,
    Postpone,
    PostponeUntil,
    Stuck,
    Schedule,
}

impl Action {
    pub const ALL: [Action; 19] = [
        Action::Convert,
        Action::ConvertEvent,
        Action::ConvertNote,
        Action::Open,
        Action::Skip,
        Action::Start,
        Action::StartTimed,
        Action::Complete,
        Action::Reopen,
        Action::Edit,
        Action::Archive,
        Action::Unarchive,
        Action::AddToday,
        Action::RemoveToday,
        Action::MoveUp,
        Action::Postpone,
        Action::PostponeUntil,
        Action::Stuck,
        Action::Schedule,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Action::Convert => strings::CONVERT,
            Action::ConvertEvent => strings::CONVERT_EVENT,
            Action::ConvertNote => strings::CONVERT_NOTE,
            Action::Open => strings::OPEN_PROJECT,
            Action::Skip => strings::SKIP,
            Action::Start => strings::START,
            Action::StartTimed => strings::START_TIMED,
            Action::Schedule => strings::SCHEDULE,
            Action::Complete => strings::COMPLETE,
            Action::Reopen => strings::REOPEN,
            Action::Edit => strings::EDIT,
            Action::Archive => strings::ARCHIVE,
            Action::Unarchive => strings::UNARCHIVE,
            Action::AddToday => strings::ADD_TODAY,
            Action::RemoveToday => strings::REMOVE_TODAY,
            Action::MoveUp => strings::MOVE_UP,
            Action::Postpone => strings::POSTPONE,
            Action::PostponeUntil => strings::POSTPONE_UNTIL,
            Action::Stuck => strings::STUCK,
        }
    }
}

// Only the first five have a button. All of them are in the menu.
const OPEN_ACTIONS: &[Action] = &[
    Action::Complete,
    Action::AddToday,
    Action::Edit,
    Action::Postpone,
    Action::Archive,
    Action::Schedule,
    Action::Start,
    Action::StartTimed,
    Action::PostponeUntil,
];
const PRIORITY_ACTIONS: &[Action] = &[
    Action::Complete,
    Action::RemoveToday,
    Action::MoveUp,
    Action::Edit,
    Action::Postpone,
    Action::Schedule,
    Action::Start,
    Action::StartTimed,
    Action::PostponeUntil,
];
const SUGGESTION_ACTIONS: &[Action] = &[
    Action::Complete,
    Action::Edit,
    Action::Postpone,
    Action::Schedule,
    Action::Start,
    Action::StartTimed,
    Action::PostponeUntil,
];
const ATTENTION_ACTIONS: &[Action] = &[
    Action::Complete,
    Action::AddToday,
    Action::Edit,
    Action::Postpone,
    Action::Schedule,
    Action::Start,
    Action::StartTimed,
    Action::PostponeUntil,
];
const EVENT_ACTIONS: &[Action] = &[Action::Edit, Action::Archive];
const REPEATED_ACTIONS: &[Action] = &[Action::Edit, Action::Skip, Action::Archive];
const PROJECT_ACTIONS: &[Action] = &[
    Action::Open,
    Action::Complete,
    Action::Edit,
    Action::Archive,
];
const COMPLETED_PROJECT_ACTIONS: &[Action] =
    &[Action::Open, Action::Reopen, Action::Edit, Action::Archive];
const COMPLETED_ACTIONS: &[Action] = &[Action::Reopen, Action::Edit, Action::Archive];

/// Button of the card at the top of Today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardButton {
    UsePlan,
    Adjust,
    Task(Action, TaskId),
    Pause,
    Resume,
    /// Ends the session and leaves its task as it is.
    Finish,
    /// Ends the session and marks its task as done.
    FinishDone(TaskId),
}

impl CardButton {
    pub fn title(self) -> &'static str {
        match self {
            CardButton::UsePlan => strings::USE_PLAN,
            CardButton::Adjust => strings::ADJUST,
            CardButton::Task(action, _) => action.title(),
            CardButton::Pause => strings::PAUSE,
            CardButton::Resume => strings::RESUME,
            CardButton::Finish => strings::END_SESSION,
            CardButton::FinishDone(_) => strings::COMPLETE,
        }
    }
}

/// The one thing Today puts first: a next action or a proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub label: &'static str,
    pub title: String,
    pub text: String,
    pub buttons: Vec<CardButton>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    /// Instead of the title of the section.
    pub heading: Option<String>,
    pub caption: String,
    pub empty: &'static str,
    pub card: Option<Card>,
    pub rows: Vec<Row>,
}

/// Dates ahead that the review looks at.
const REVIEW_DAYS: i64 = 7;

/// Date formatting belongs to the system locale, so the caller provides it.
pub trait DateText {
    fn day(&self, date: NaiveDate) -> String;
    /// With the day of the week.
    fn long_day(&self, date: NaiveDate) -> String;
    /// Time of day in the current zone.
    fn time(&self, at: Timestamp) -> String;
}

pub fn pending_count(snapshot: &Snapshot) -> usize {
    let pending = |item: &&InboxItem| item.state == InboxState::Pending;
    snapshot.inbox.iter().filter(pending).count()
}

/// Calendar date of an instant where the user is.
fn local_date(at: Timestamp, snapshot: &Snapshot) -> NaiveDate {
    at.with_timezone(&snapshot.today.timezone).date_naive()
}

pub fn screen(snapshot: &Snapshot, view: View<'_>, dates: &dyn DateText) -> Screen {
    let View {
        section, filter, ..
    } = view;
    match section {
        Section::Today => Screen {
            caption: match view.notice {
                Some(notice) => notice.to_owned(),
                None if is_focusing(snapshot) => strings::FOCUS_CAPTION.to_owned(),
                None => String::new(),
            },
            ..today(snapshot, dates)
        },
        Section::Inbox => inbox(snapshot, filter == 1, dates),
        Section::Tasks => tasks(snapshot, filter, dates),
        Section::Agenda => agenda(snapshot, view, dates),
        Section::Projects => {
            let open = snapshot
                .projects
                .iter()
                .find(|p| Some(p.id) == view.project);
            match open {
                Some(project) => project_screen(project, snapshot, dates),
                None => projects(snapshot, filter),
            }
        }
        Section::Notes => notes(snapshot, filter == 1, dates),
        Section::Routines => routines(snapshot, view, dates),
        Section::Review => review(snapshot, dates),
        Section::Search => search(snapshot, view.query, dates),
    }
}

/// Everything that has the words, whatever its state, with its usual actions.
fn search(snapshot: &Snapshot, text: &str, dates: &dyn DateText) -> Screen {
    let screen = |caption, empty, rows| Screen {
        heading: None,
        caption,
        empty,
        card: None,
        rows,
    };
    let caption = strings::SEARCH_CAPTION.to_owned();
    let Some(query) = Query::new(text) else {
        return screen(caption, strings::EMPTY_SEARCH, vec![]);
    };
    let found = matching(snapshot, &query);
    let all_tasks = (0..3).flat_map(|filter| tasks(snapshot, filter, dates).rows);
    let all_notes = [false, true].into_iter();
    let all_notes = all_notes.flat_map(|archived| notes(snapshot, archived, dates).rows);
    let entries = [false, true].into_iter();
    let entries = entries.flat_map(|archived| inbox(snapshot, archived, dates).rows);
    let projects = snapshot.projects.iter().map(|p| project_row(p, snapshot));
    // The latest first: old appointments are rarely what one looks for.
    let events = snapshot.events.iter().rev().map(|event| Row {
        actions: if event.archived {
            &[Action::Unarchive]
        } else {
            EVENT_ACTIONS
        },
        // The appointment itself, not one of its times.
        id: Some(RowId::Event(event.id)),
        ..dated_event_row(event, snapshot, dates)
    });
    let routines = in_order(snapshot.routines.iter()).map(|routine| Row {
        subtitle: weekdays_text(routine.content.weekdays),
        actions: if routine.archived {
            &[Action::Unarchive]
        } else {
            &[Action::Edit, Action::Archive]
        },
        ..routine_row(routine)
    });
    let keep = |rows: &mut dyn Iterator<Item = Row>| -> Vec<Row> {
        let rows = rows.filter(|row| row.id.is_some_and(|id| found.contains(&id)));
        rows.map(|row| {
            let archived = row.actions.contains(&Action::Unarchive);
            let archived = archived.then(|| strings::IS_ARCHIVED.to_owned());
            Row {
                subtitle: join([archived, Some(row.subtitle)]),
                ..row
            }
        })
        .collect()
    };
    let mut rows = Vec::new();
    let mut count = 0;
    for (title, group) in [
        (strings::TASKS, keep(&mut { all_tasks })),
        (strings::PROJECTS, keep(&mut { projects })),
        (strings::NOTES, keep(&mut { all_notes })),
        (strings::INBOX, keep(&mut { entries })),
        (strings::AGENDA, keep(&mut { events })),
        (strings::ROUTINES, keep(&mut { routines })),
    ] {
        if !group.is_empty() {
            count += group.len();
            rows.push(Row::heading(title));
            rows.extend(group);
        }
    }
    let caption = if count > 0 {
        strings::found(count)
    } else {
        caption
    };
    screen(caption, strings::NOTHING_FOUND, rows)
}

/// Looks in everything the user wrote about each record.
fn matching(snapshot: &Snapshot, query: &Query) -> HashSet<RowId> {
    let mut found = HashSet::new();
    let mut look = |id, texts: &[Option<&str>]| {
        if query.matches(texts.iter().flatten().copied()) {
            found.insert(id);
        }
    };
    for task in &snapshot.tasks {
        let content = &task.content;
        let texts = [
            Some(content.title.as_str()),
            Some(content.details.as_str()),
            content.next_action.as_deref(),
            content.waiting_for.as_deref(),
        ];
        look(RowId::Task(task.id), &texts);
    }
    for project in &snapshot.projects {
        let content = &project.content;
        let texts = [Some(content.title.as_str()), content.outcome.as_deref()];
        look(RowId::Project(project.id), &texts);
    }
    for note in &snapshot.notes {
        let content = &note.content;
        let title = content.title.as_ref().map(Title::as_str);
        look(RowId::Note(note.id), &[title, Some(content.body.as_str())]);
    }
    for item in &snapshot.inbox {
        look(RowId::Item(item.id), &[Some(item.text.as_str())]);
    }
    for event in &snapshot.events {
        let content = &event.content;
        let texts = [content.title.as_str(), content.details.as_str()];
        look(RowId::Event(event.id), &texts.map(Some));
    }
    for routine in &snapshot.routines {
        let content = &routine.content;
        let texts = [
            Some(content.cue.as_str()),
            Some(content.action.as_str()),
            content.minimum.as_deref(),
        ];
        look(RowId::Routine(routine.id), &texts);
    }
    found
}

fn is_focusing(snapshot: &Snapshot) -> bool {
    let session = snapshot.focus.as_ref();
    session.is_some_and(FocusSession::is_running)
}

/// Gathers what is worth a look once a week. Every row can be acted upon here,
/// and nothing happens if the review is never made.
fn review(snapshot: &Snapshot, dates: &dyn DateText) -> Screen {
    let today = &snapshot.today;
    let week = snapshot.now + Duration::days(REVIEW_DAYS);
    let open = || {
        let tasks = snapshot.tasks.iter();
        tasks.filter(|task| task.state == TaskState::Open)
    };
    let is_due = |task: &&Task| {
        let due = task.content.due.map(|due| due.expires());
        due.is_some_and(|due| due <= week)
    };
    let with_actions = |task: &Task| Row {
        actions: OPEN_ACTIONS,
        ..task_row(task, snapshot, dates)
    };
    let mut due: Vec<&Task> = open().filter(is_due).collect();
    due.sort_by_key(|task| (task.content.due.map(|due| due.expires()), task.id));
    let waiting = open().filter(|task| task.content.waiting_for.is_some() && !is_due(task));
    let events = TimeSpan::new(snapshot.now, week)
        .into_iter()
        .flat_map(|week| active_events(snapshot, week))
        .map(|event| dated_event_row(&event, snapshot, dates));
    let stuck = snapshot.projects.iter().filter(|project| {
        project.is_active() && project.next_task(&snapshot.tasks, today.date).is_none()
    });
    let active = snapshot.routines.iter();
    let active = active.filter(|routine| !routine.archived && routine.content.active);
    let routines = in_order(active).map(|routine| {
        let count = |mark| {
            let own = |r: &&RoutineRecord| r.routine == routine.id && r.mark == mark;
            snapshot.records.iter().filter(own).count()
        };
        Row {
            subtitle: strings::routine_week(count(RoutineMark::Done), count(RoutineMark::Skipped)),
            actions: &[Action::Edit, Action::Archive],
            ..routine_row(routine)
        }
    });
    let mut rows = Vec::new();
    for (title, group) in [
        (strings::REVIEW_INBOX, inbox(snapshot, false, dates).rows),
        (
            strings::REVIEW_DUE,
            due.into_iter().map(with_actions).collect(),
        ),
        (strings::REVIEW_EVENTS, events.collect()),
        (
            strings::REVIEW_PROJECTS,
            stuck.map(|p| project_row(p, snapshot)).collect(),
        ),
        (strings::REVIEW_WAITING, waiting.map(with_actions).collect()),
        (strings::REVIEW_ROUTINES, routines.collect()),
    ] {
        if !group.is_empty() {
            rows.push(Row::heading(title));
            rows.extend(group);
        }
    }
    let last = snapshot.last_review;
    Screen {
        heading: None,
        caption: last.map_or_else(
            || strings::REVIEW_CAPTION.to_owned(),
            |date| strings::last_review(&dates.day(date)),
        ),
        empty: strings::EMPTY_REVIEW,
        card: None,
        rows,
    }
}

fn routines(snapshot: &Snapshot, view: View<'_>, dates: &dyn DateText) -> Screen {
    let (empty, actions): (_, &[Action]) = match view.filter {
        0 => (strings::EMPTY_ROUTINES, &[Action::Edit, Action::Archive]),
        1 => (
            strings::EMPTY_ROUTINES_PAUSED,
            &[Action::Edit, Action::Archive],
        ),
        _ => (strings::EMPTY_ROUTINES_ARCHIVED, &[Action::Unarchive]),
    };
    let shown = |routine: &&Routine| match view.filter {
        0 => !routine.archived && routine.content.active,
        1 => !routine.archived && !routine.content.active,
        _ => routine.archived,
    };
    let rows = in_order(snapshot.routines.iter().filter(shown)).map(|routine| {
        let content = &routine.content;
        let remind = content.remind.then(|| strings::WITH_REMINDER.to_owned());
        Row {
            subtitle: join([
                Some(weekdays_text(content.weekdays)),
                routine_facts(routine, snapshot, dates),
                remind,
            ]),
            actions,
            ..routine_row(routine)
        }
    });
    Screen {
        heading: None,
        caption: view.notice.unwrap_or(strings::ROUTINES_CAPTION).to_owned(),
        empty,
        card: None,
        rows: rows.collect(),
    }
}

/// By time, and those without one at the end.
fn in_order<'a>(routines: impl Iterator<Item = &'a Routine>) -> impl Iterator<Item = &'a Routine> {
    let mut routines: Vec<_> = routines.collect();
    routines.sort_by_key(|routine| {
        let time = routine.content.time;
        (time.is_none(), time, routine.created_at, routine.id)
    });
    routines.into_iter()
}

fn weekdays_text(days: Weekdays) -> String {
    match days {
        Weekdays::ALL => strings::EVERY_DAY.to_owned(),
        Weekdays::WORKING => strings::WORKING_DAYS.to_owned(),
        _ => {
            let name = |day: Weekday| strings::WEEKDAYS[day.num_days_from_monday() as usize];
            days.iter().map(name).collect::<Vec<_>>().join(", ")
        }
    }
}

/// Without subtitle nor actions: each list adds its own.
fn routine_row(routine: &Routine) -> Row {
    let content = &routine.content;
    Row {
        id: Some(RowId::Routine(routine.id)),
        title: strings::routine(content.cue.as_str(), content.action.as_str()),
        subtitle: String::new(),
        actions: &[],
    }
}

fn routine_facts(routine: &Routine, snapshot: &Snapshot, dates: &dyn DateText) -> Option<String> {
    let content = &routine.content;
    let today = &snapshot.today;
    let time = content.time.map(|time| {
        let at = local_instant(today.date, time, today.timezone);
        strings::around(&dates.time(at))
    });
    let minimum = content.minimum.as_deref().map(strings::at_least);
    let facts = join([time, minimum]);
    (!facts.is_empty()).then_some(facts)
}

/// Those of today, with what the user said about them. Dates gone by are not
/// mentioned: a routine that was not done leaves nothing pending.
fn todays_routines(snapshot: &Snapshot, dates: &dyn DateText) -> Vec<Row> {
    let date = snapshot.today.date;
    let routines = snapshot.routines.iter().filter(|r| r.is_for(date));
    let row = |routine: &Routine| {
        let record = snapshot
            .records
            .iter()
            .find(|record| record.routine == routine.id && record.date == date);
        let (state, actions): (_, &[Action]) = match record.map(|record| record.mark) {
            None => (None, &[Action::Complete, Action::Skip, Action::Edit]),
            Some(RoutineMark::Done) => (Some(strings::DONE), &[Action::Reopen]),
            Some(RoutineMark::Skipped) => {
                (Some(strings::SKIPPED), &[Action::Complete, Action::Reopen])
            }
        };
        Row {
            subtitle: join([
                state.map(str::to_owned),
                routine_facts(routine, snapshot, dates),
            ]),
            actions,
            ..routine_row(routine)
        }
    };
    in_order(routines).map(row).collect()
}

/// The reminders that must be pending, with their text.
pub fn notices(snapshot: &Snapshot, dates: &dyn DateText) -> Vec<Notice> {
    let input = ReminderInput {
        now: snapshot.now,
        timezone: snapshot.today.timezone,
        tasks: &snapshot.tasks,
        events: &snapshot.events,
        routines: &snapshot.routines,
        records: &snapshot.records,
        focus: snapshot.focus.as_ref(),
    };
    let text = |subject| match subject {
        ReminderSubject::Task(id) => {
            let task = snapshot.tasks.iter().find(|task| task.id == id)?;
            let step = task.content.next_action.as_deref();
            let title = task.content.title.as_str();
            Some((title, step.map(strings::first_step).unwrap_or_default()))
        }
        ReminderSubject::Event(id, start) => {
            let event = snapshot.events.iter().find(|event| event.id == id)?;
            let start = dates.time(start);
            Some((event.content.title.as_str(), strings::starts_at(&start)))
        }
        ReminderSubject::Focus(_) => {
            let id = snapshot.focus.as_ref().and_then(|session| session.task);
            let task = snapshot.tasks.iter().find(|task| Some(task.id) == id);
            let task = task.map(|task| task.content.title.as_str().to_owned());
            Some((strings::FOCUS_REACHED_TITLE, task.unwrap_or_default()))
        }
        ReminderSubject::Routine(id) => {
            let routine = snapshot.routines.iter().find(|r| r.id == id)?;
            let content = &routine.content;
            Some((content.action.as_str(), content.cue.as_str().to_owned()))
        }
    };
    let found = reminders(&input).into_iter().filter_map(|reminder| {
        let (title, body) = text(reminder.subject)?;
        Some(Notice {
            key: reminder.key,
            time: reminder.time,
            title: title.to_owned(),
            body,
        })
    });
    found.collect()
}

fn projects(snapshot: &Snapshot, filter: usize) -> Screen {
    let (state, empty) = match filter {
        0 => (Some(ProjectState::Active), strings::EMPTY_PROJECTS),
        1 => (Some(ProjectState::OnHold), strings::EMPTY_PROJECTS_ON_HOLD),
        2 => (
            Some(ProjectState::Completed),
            strings::EMPTY_PROJECTS_COMPLETED,
        ),
        _ => (None, strings::EMPTY_PROJECTS_ARCHIVED),
    };
    let shown = |project: &&Project| match state {
        Some(state) => !project.archived && project.content.state == state,
        None => project.archived,
    };
    let rows = snapshot.projects.iter().filter(shown);
    Screen {
        heading: None,
        caption: strings::PROJECTS_CAPTION.to_owned(),
        empty,
        card: None,
        rows: rows.map(|p| project_row(p, snapshot)).collect(),
    }
}

fn project_row(project: &Project, snapshot: &Snapshot) -> Row {
    let content = &project.content;
    let next = project.next_task(&snapshot.tasks, snapshot.today.date);
    let next = project.is_active().then(|| match next {
        Some(task) => strings::next_step(next_action(task)),
        None => strings::NO_NEXT_STEP.to_owned(),
    });
    let open = project.open_tasks(&snapshot.tasks);
    Row {
        id: Some(RowId::Project(project.id)),
        title: content.title.as_str().to_owned(),
        subtitle: join([
            next,
            (open > 0).then(|| strings::open_tasks(open)),
            content.outcome.clone(),
        ]),
        actions: match content.state {
            _ if project.archived => &[Action::Open, Action::Unarchive],
            ProjectState::Completed => COMPLETED_PROJECT_ACTIONS,
            ProjectState::Active | ProjectState::OnHold => PROJECT_ACTIONS,
        },
    }
}

fn project_screen(project: &Project, snapshot: &Snapshot, dates: &dyn DateText) -> Screen {
    let content = &project.content;
    let mut own = snapshot.clone();
    own.tasks.retain(|t| t.content.project == Some(project.id));
    own.notes.retain(|n| n.content.project == Some(project.id));
    // So that its rows do not repeat the name of the project.
    own.projects.clear();
    let mut rows = Vec::new();
    for (title, group) in [
        (strings::PROJECT_OPEN, open_tasks(&own, dates)),
        (strings::PROJECT_NOTES, notes(&own, false, dates).rows),
        (strings::PROJECT_DONE, tasks(&own, 1, dates).rows),
    ] {
        if !group.is_empty() {
            rows.push(Row::heading(title));
            rows.extend(group);
        }
    }
    let paused = content.state == ProjectState::OnHold;
    let caption = join([
        paused.then(|| strings::ON_HOLD_LONG.to_owned()),
        content.outcome.clone(),
    ]);
    Screen {
        heading: Some(content.title.as_str().to_owned()),
        caption: if caption.is_empty() {
            strings::PROJECT_CAPTION.to_owned()
        } else {
            caption
        },
        empty: strings::EMPTY_PROJECT,
        card: None,
        rows,
    }
}

/// Last edited first.
fn notes(snapshot: &Snapshot, archived: bool, dates: &dyn DateText) -> Screen {
    let mut notes: Vec<&Note> = snapshot
        .notes
        .iter()
        .filter(|note| note.archived == archived)
        .collect();
    notes.sort_by_key(|note| (std::cmp::Reverse(note.updated_at), note.id));
    let rows = notes.into_iter().map(|note| {
        let content = &note.content;
        let body = single_line(content.body.as_str());
        let edited = strings::edited_on(&dates.day(local_date(note.updated_at, snapshot)));
        let project = project_title(content.project, snapshot);
        let (title, preview) = match &content.title {
            Some(title) => (title.as_str().to_owned(), Some(body)),
            None => (body, None),
        };
        Row {
            id: Some(RowId::Note(note.id)),
            title,
            subtitle: join([Some(edited), project, preview]),
            actions: if archived {
                &[Action::Unarchive]
            } else {
                &[Action::Edit, Action::Archive]
            },
        }
    });
    Screen {
        heading: None,
        caption: strings::NOTES_CAPTION.to_owned(),
        empty: if archived {
            strings::EMPTY_NOTES_ARCHIVED
        } else {
            strings::EMPTY_NOTES
        },
        card: None,
        rows: rows.collect(),
    }
}

fn project_title(id: Option<ProjectId>, snapshot: &Snapshot) -> Option<String> {
    let project = snapshot.projects.iter().find(|p| Some(p.id) == id)?;
    let name = strings::in_project(project.content.title.as_str());
    let paused = project.content.state == ProjectState::OnHold;
    let paused = paused.then(|| strings::PROJECT_ON_HOLD.to_owned());
    Some(join([Some(name), paused]))
}

/// What to do now for a task: its first step or, without one, the task.
fn next_action(task: &Task) -> &str {
    let content = &task.content;
    let step = content.next_action.as_deref();
    step.unwrap_or(content.title.as_str())
}

/// How long to reserve for a task and, if the planner found it, when.
pub fn block_proposal(snapshot: &Snapshot, id: TaskId) -> (u16, Option<TimeSpan>) {
    let suggestions = &snapshot.today.proposal.suggestions;
    let slot = suggestions.iter().find(|s| s.task == id);
    let task = snapshot.tasks.iter().find(|task| task.id == id);
    let estimate = task.and_then(|task| task.content.estimate);
    (
        estimate.map_or(PROVISIONAL_MINUTES, |e| e.minutes()),
        slot.and_then(|s| s.slot),
    )
}

fn agenda(snapshot: &Snapshot, view: View<'_>, dates: &dyn DateText) -> Screen {
    let first = view.day.unwrap_or(snapshot.today.date);
    let days = agenda_step(view.filter);
    if days == 0 {
        let archived = snapshot.events.iter().filter(|event| event.archived);
        // The one that would have happened last goes first.
        let rows = archived.rev().map(|event| Row {
            id: Some(RowId::Event(event.id)),
            actions: &[Action::Unarchive],
            ..event_row(event, snapshot, dates)
        });
        return Screen {
            heading: None,
            caption: strings::AGENDA_ARCHIVED_CAPTION.to_owned(),
            empty: strings::EMPTY_AGENDA_ARCHIVED,
            card: None,
            rows: rows.collect(),
        };
    }
    let mut rows = Vec::new();
    let mut listed: Vec<(EventId, Timestamp)> = Vec::new();
    let key = |event: &CalendarEvent| (event.id, event.content.span.start());
    for day in first.iter_days().take(days as usize) {
        let span = TimeSpan::of_day(day, snapshot.today.timezone);
        // One that lasts several days is only listed the first of them.
        let events: Vec<_> = active_events(snapshot, span)
            .into_iter()
            .filter(|event| !listed.contains(&key(event)))
            .collect();
        listed.extend(events.iter().map(key));
        if days > 1 && !events.is_empty() {
            rows.push(Row::heading(dates.long_day(day)));
        }
        rows.extend(events.iter().map(|e| event_row(e, snapshot, dates)));
    }
    let (caption, empty) = if days == 1 {
        (dates.long_day(first), strings::EMPTY_DAY)
    } else {
        let last = first + Duration::days(days - 1);
        let caption = strings::day_range(&dates.day(first), &dates.day(last));
        (caption, strings::EMPTY_WEEK)
    };
    Screen {
        heading: None,
        caption,
        empty,
        card: None,
        rows,
    }
}

/// In order, with every time of the ones that repeat.
fn active_events(snapshot: &Snapshot, span: TimeSpan) -> Vec<CalendarEvent> {
    let events = snapshot.events.iter();
    let mut found: Vec<_> = events.flat_map(|event| event.times_in(span)).collect();
    found.sort_by_key(|event| (event.content.span, event.id));
    found
}

fn event_row(event: &CalendarEvent, snapshot: &Snapshot, dates: &dyn DateText) -> Row {
    let span = event.content.span;
    let kind = match event.content.kind {
        EventKind::Fixed => strings::APPOINTMENT,
        EventKind::Planned(_) => strings::BLOCK,
    };
    let task = snapshot.tasks.iter().find(|t| Some(t.id) == event.task());
    let done = task.is_some_and(|task| matches!(task.state, TaskState::Completed { .. }));
    let mut others = active_events(snapshot, span).into_iter();
    let overlap = others.find(|other| other.id != event.id && !event.archived);
    let repeat = event.content.repeat.as_ref();
    Row {
        id: Some(match repeat {
            Some(_) => RowId::EventOn(event.id, event.date()),
            None => RowId::Event(event.id),
        }),
        title: event.content.title.as_str().to_owned(),
        subtitle: join([
            Some(time_range(span, snapshot, dates)),
            Some(kind.to_owned()),
            repeat.map(|repeat| strings::every(repeat.every).to_owned()),
            done.then(|| strings::DONE.to_owned()),
            overlap.map(|other| strings::overlaps(other.content.title.as_str())),
            reminder_before(event, snapshot),
        ]),
        actions: match repeat {
            Some(_) => REPEATED_ACTIONS,
            None => EVENT_ACTIONS,
        },
    }
}

/// For lists that do not say the day in a heading.
fn dated_event_row(event: &CalendarEvent, snapshot: &Snapshot, dates: &dyn DateText) -> Row {
    let row = event_row(event, snapshot, dates);
    let day = dates.day(local_date(event.content.span.start(), snapshot));
    Row {
        subtitle: join([Some(day), Some(row.subtitle)]),
        ..row
    }
}

/// Only while it can still arrive.
fn reminder_before(event: &CalendarEvent, snapshot: &Snapshot) -> Option<String> {
    let minutes = event.content.remind_minutes.filter(|_| !event.archived)?;
    let at = event.content.span.start() - Duration::minutes(minutes.into());
    (at > snapshot.now).then(|| strings::reminder(&strings::before_start(minutes)))
}

/// Only the times within today or the listed day; with dates otherwise.
fn time_range(span: TimeSpan, snapshot: &Snapshot, dates: &dyn DateText) -> String {
    let (start, end) = (span.start(), span.end());
    let (from, to) = (local_date(start, snapshot), local_date(end, snapshot));
    if from == to {
        return strings::time_range(&dates.time(start), &dates.time(end));
    }
    let moment = |day, at| strings::at_time(&dates.day(day), &dates.time(at));
    strings::day_range(&moment(from, start), &moment(to, end))
}

fn today(snapshot: &Snapshot, dates: &dyn DateText) -> Screen {
    let today = &snapshot.today;
    let proposal = &today.proposal;
    let find = |id: TaskId| snapshot.tasks.iter().find(|task| task.id == id);
    let mut rows = Vec::new();
    let focusing = is_focusing(snapshot);
    // While focusing only what needs attention is left.
    let shown = |task: &&Task| !focusing || proposal.attention.iter().any(|a| a.task == task.id);

    if let Some(plan) = &today.plan {
        let selected = plan.selected().filter_map(find).filter(shown).count();
        let done: Vec<_> = plan
            .in_state(PlanItemState::Done)
            .filter_map(find)
            .filter(|task| matches!(task.state, TaskState::Completed { .. }) && !focusing)
            .collect();
        if selected + done.len() > 0 {
            rows.push(Row::heading(strings::priorities(
                selected,
                DailyPlan::MAX_PRIORITIES,
            )));
        }
        for task in plan.selected().filter_map(find).filter(shown) {
            let row = task_row(task, snapshot, dates);
            let suggestions = &proposal.suggestions;
            let slot = suggestions.iter().find(|s| s.task == task.id);
            let slot = slot.and_then(|s| slot_text(s, snapshot, dates));
            rows.push(Row {
                subtitle: join([slot, Some(row.subtitle)]),
                actions: PRIORITY_ACTIONS,
                ..row
            });
        }
        rows.extend(done.into_iter().map(|task| Row {
            subtitle: strings::DONE.to_owned(),
            actions: &[Action::Reopen],
            ..task_row(task, snapshot, dates)
        }));
    } else if !proposal.suggestions.is_empty() {
        let suggestions = proposal.suggestions.iter().filter_map(|suggestion| {
            let task = find(suggestion.task).filter(|task| shown(task))?;
            Some(suggestion_row(suggestion, task, snapshot, dates))
        });
        let suggestions: Vec<Row> = suggestions.collect();
        if !suggestions.is_empty() {
            rows.push(Row::heading(strings::SUGGESTIONS));
            rows.extend(suggestions);
        }
    }

    // Those in the plan are already in the list above.
    let mut left_out = proposal
        .attention
        .iter()
        .filter_map(|a| Some((find(a.task)?, a.left_out?)))
        .peekable();
    if left_out.peek().is_some() {
        rows.push(Row::heading(strings::ATTENTION));
    }
    for (task, reason) in left_out {
        let row = task_row(task, snapshot, dates);
        let reason = match reason {
            LeftOut::DoesNotFit => Some(strings::DOES_NOT_FIT),
            LeftOut::NoGap => Some(strings::NO_GAP),
            LeftOut::NotSelected => Some(strings::NOT_SELECTED),
            // The subtitle already says that it is waiting or postponed.
            LeftOut::NotAvailable => None,
        };
        rows.push(Row {
            subtitle: join([Some(row.subtitle), reason.map(str::to_owned)]),
            actions: ATTENTION_ACTIONS,
            ..row
        });
    }

    let routines = todays_routines(snapshot, dates);
    if !routines.is_empty() && !focusing {
        rows.push(Row::heading(strings::TODAY_ROUTINES));
        rows.extend(routines);
    }

    let day = TimeSpan::of_day(today.date, today.timezone);
    let mut events = day
        .after(snapshot.now)
        .into_iter()
        .flat_map(|rest| active_events(snapshot, rest))
        .peekable();
    if events.peek().is_some() {
        rows.push(Row::heading(strings::TODAY_AGENDA));
    }
    rows.extend(events.map(|event| event_row(&event, snapshot, dates)));
    Screen {
        heading: None,
        caption: String::new(),
        empty: strings::EMPTY_TODAY,
        card: card(snapshot, dates),
        rows,
    }
}

/// When it is reserved or, if it is not, when the planner found room for it.
fn slot_text(suggestion: &Suggestion, snapshot: &Snapshot, dates: &dyn DateText) -> Option<String> {
    let slot = suggestion.slot?;
    let range = time_range(slot, snapshot, dates);
    let reserved = active_events(snapshot, slot)
        .iter()
        .any(|e| e.task() == Some(suggestion.task));
    Some(if reserved {
        strings::reserved(&range)
    } else {
        strings::could_be(&range)
    })
}

fn suggestion_row(
    suggestion: &Suggestion,
    task: &Task,
    snapshot: &Snapshot,
    dates: &dyn DateText,
) -> Row {
    let row = task_row(task, snapshot, dates);
    // Deadlines and importance are already in the subtitle.
    let reason = (suggestion.rank == Rank::Other).then(|| strings::FITS_TODAY.to_owned());
    let minutes = suggestion
        .provisional
        .then(|| strings::provisional_minutes(suggestion.minutes));
    Row {
        subtitle: join([
            slot_text(suggestion, snapshot, dates),
            Some(row.subtitle),
            minutes,
            reason,
        ]),
        actions: SUGGESTION_ACTIONS,
        ..row
    }
}

fn card(snapshot: &Snapshot, dates: &dyn DateText) -> Option<Card> {
    let today = &snapshot.today;
    let proposal = &today.proposal;
    if let Some(session) = &snapshot.focus {
        return Some(focus_card(session, snapshot));
    }
    let Some(plan) = &today.plan else {
        if !snapshot.tasks.iter().any(|t| t.state == TaskState::Open) {
            return None;
        }
        let label = if today.returning {
            strings::RETURNING
        } else {
            strings::PROPOSAL
        };
        if proposal.suggestions.is_empty() {
            let (title, text) = if proposal.deferred.is_empty() {
                (strings::NOTHING_AVAILABLE, strings::NOTHING_AVAILABLE_TEXT)
            } else {
                (strings::NOTHING_FITS, strings::NOTHING_FITS_TEXT)
            };
            return Some(Card {
                label,
                title: title.to_owned(),
                text: text.to_owned(),
                buttons: vec![CardButton::Adjust],
            });
        }
        let minutes = proposal.suggestions.iter().map(|s| u32::from(s.minutes));
        let mut text = strings::proposal_text(
            today.capacity.minutes(),
            proposal.budget,
            proposal.deferred.len(),
            proposal.open_minutes,
            proposal.booked_minutes,
        );
        if today.returning {
            text = format!("{text} {}", strings::REST_IS_SAFE);
        }
        return Some(Card {
            label,
            title: strings::proposal_title(proposal.suggestions.len(), minutes.sum()),
            text,
            buttons: vec![CardButton::UsePlan, CardButton::Adjust],
        });
    };

    let next = plan
        .selected()
        .find_map(|id| snapshot.tasks.iter().find(|task| task.id == id));
    let Some(task) = next else {
        return Some(Card {
            label: strings::PLAN_OF_TODAY,
            title: strings::NOTHING_LEFT.to_owned(),
            text: strings::NOTHING_LEFT_TEXT.to_owned(),
            buttons: vec![CardButton::Adjust],
        });
    };
    let content = &task.content;
    let title = content.title.as_str();
    let details = join([
        content.next_action.is_some().then(|| title.to_owned()),
        Some(facts(task, snapshot, dates)),
    ]);
    let over = proposal.free_minutes < 0;
    let warning = over.then(|| strings::over_budget(-proposal.free_minutes));
    let lines: Vec<String> = [Some(details), warning]
        .into_iter()
        .flatten()
        .filter(|line| !line.is_empty())
        .collect();
    let act = |action| CardButton::Task(action, task.id);
    Some(Card {
        label: strings::NEXT_ACTION,
        title: next_action(task).to_owned(),
        text: lines.join("\n"),
        buttons: vec![
            act(Action::Start),
            act(Action::Complete),
            act(Action::Stuck),
            act(Action::Postpone),
            CardButton::Adjust,
        ],
    })
}

fn focus_card(session: &FocusSession, snapshot: &Snapshot) -> Card {
    let task = snapshot.tasks.iter().find(|t| Some(t.id) == session.task);
    let title = task.map_or(strings::FOCUS_FREE, next_action);
    let whole = task.filter(|task| task.content.next_action.is_some());
    let time = strings::focus_time(
        session.active_seconds / 60,
        session.planned.map(|time| time.minutes()),
    );
    let details = join([
        whole.map(|task| task.content.title.as_str().to_owned()),
        Some(time),
    ]);
    let (label, note, toggle) = match session.state {
        FocusState::Paused { interrupted: true } => (
            strings::FOCUS_INTERRUPTED,
            Some(strings::FOCUS_INTERRUPTED_TEXT),
            CardButton::Resume,
        ),
        FocusState::Paused { .. } => (strings::FOCUS_PAUSED, None, CardButton::Resume),
        FocusState::Running | FocusState::Ended { .. } => {
            let over = session.reached_plan().then_some(strings::FOCUS_REACHED);
            (strings::FOCUSING, over, CardButton::Pause)
        }
    };
    let lines: Vec<&str> = [Some(details.as_str()), note]
        .into_iter()
        .flatten()
        .collect();
    let mut buttons = vec![toggle, CardButton::Finish];
    // The step can be stuck now that it has been tried.
    if let Some(task) = task.filter(|task| task.state == TaskState::Open) {
        buttons.push(CardButton::FinishDone(task.id));
        buttons.push(CardButton::Task(Action::Stuck, task.id));
    }
    Card {
        label,
        title: title.to_owned(),
        text: lines.join("\n"),
        buttons,
    }
}

fn join<const N: usize>(parts: [Option<String>; N]) -> String {
    let parts: Vec<String> = parts
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect();
    parts.join(" · ")
}

fn inbox(snapshot: &Snapshot, archived: bool, dates: &dyn DateText) -> Screen {
    let (state, empty, actions): (_, _, &[Action]) = if archived {
        (
            InboxState::Archived,
            strings::EMPTY_INBOX_ARCHIVED,
            &[Action::Unarchive],
        )
    } else {
        (
            InboxState::Pending,
            strings::EMPTY_INBOX,
            &[
                Action::Convert,
                Action::ConvertEvent,
                Action::ConvertNote,
                Action::Archive,
            ],
        )
    };
    let rows = snapshot
        .inbox
        .iter()
        .filter(|item| item.state == state)
        .map(|item| Row {
            id: Some(RowId::Item(item.id)),
            actions,
            title: single_line(item.text.as_str()),
            subtitle: strings::captured_on(&dates.day(local_date(item.created_at, snapshot))),
        })
        .collect();
    Screen {
        heading: None,
        caption: strings::INBOX_CAPTION.to_owned(),
        empty,
        card: None,
        rows,
    }
}

fn tasks(snapshot: &Snapshot, filter: usize, dates: &dyn DateText) -> Screen {
    let (rows, empty) = match filter {
        0 => (open_tasks(snapshot, dates), strings::EMPTY_TASKS_OPEN),
        1 => {
            let mut done: Vec<_> = snapshot
                .tasks
                .iter()
                .filter_map(|task| match task.state {
                    TaskState::Completed { at } => Some((at, task)),
                    _ => None,
                })
                .collect();
            done.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
            let rows = done.iter().map(|(at, task)| Row {
                subtitle: strings::completed_on(&dates.day(local_date(*at, snapshot))),
                actions: COMPLETED_ACTIONS,
                ..task_row(task, snapshot, dates)
            });
            (rows.collect(), strings::EMPTY_TASKS_COMPLETED)
        }
        _ => {
            let archived = snapshot
                .tasks
                .iter()
                .filter(|task| matches!(task.state, TaskState::Archived { .. }));
            let rows = archived.map(|task| Row {
                actions: &[Action::Unarchive],
                ..task_row(task, snapshot, dates)
            });
            (rows.collect(), strings::EMPTY_TASKS_ARCHIVED)
        }
    };
    Screen {
        heading: None,
        caption: strings::TASKS_CAPTION.to_owned(),
        empty,
        card: None,
        rows,
    }
}

/// Earliest deadline first, then tasks without one; oldest first within each.
fn open_tasks(snapshot: &Snapshot, dates: &dyn DateText) -> Vec<Row> {
    let mut open: Vec<&Task> = snapshot
        .tasks
        .iter()
        .filter(|task| task.state == TaskState::Open)
        .collect();
    open.sort_by_key(|task| {
        let due = task.content.due.map(|due| due.expires());
        (due.is_none(), due, task.created_at, task.id)
    });
    let plan = snapshot.today.plan.as_ref();
    let planned = |id| plan.is_some_and(|plan| plan.selected().any(|task| task == id));
    open.into_iter()
        .map(|task| {
            let row = task_row(task, snapshot, dates);
            if planned(task.id) {
                Row {
                    subtitle: join([Some(strings::IN_PLAN.to_owned()), Some(row.subtitle)]),
                    actions: PRIORITY_ACTIONS,
                    ..row
                }
            } else {
                Row {
                    actions: OPEN_ACTIONS,
                    ..row
                }
            }
        })
        .collect()
}

/// Deadline, estimate and availability of a task.
fn facts(task: &Task, snapshot: &Snapshot, dates: &dyn DateText) -> String {
    let content = &task.content;
    let due = content.due.map(|due| due_text(&due, snapshot, dates));
    let postponed = content
        .not_before
        .filter(|day| day.date > snapshot.today.date)
        .map(|day| strings::postponed_until(&dates.day(day.date)));
    join([
        due,
        content.important.then(|| strings::IMPORTANT.to_owned()),
        content.estimate.map(|e| strings::minutes(e.minutes())),
        content.waiting_for.as_deref().map(strings::waiting_for),
        postponed,
    ])
}

fn due_text(due: &Due, snapshot: &Snapshot, dates: &dyn DateText) -> String {
    // A time is an instant: it is shown where the user is now.
    let date = match due.time {
        Some(_) => local_date(due.expires(), snapshot),
        None => due.day.date,
    };
    let time = |text: String| match due.time {
        Some(_) => strings::at_time(&text, &dates.time(due.expires())),
        None => text,
    };
    if due.is_overdue(snapshot.now) {
        return strings::was_due_on(&time(dates.day(date)));
    }
    time(match due.days_left(snapshot.now, snapshot.today.timezone) {
        0 => strings::DUE_TODAY.to_owned(),
        1 => strings::DUE_TOMORROW.to_owned(),
        _ => strings::due_on(&dates.day(date)),
    })
}

/// A row without actions: each list adds its own.
fn task_row(task: &Task, snapshot: &Snapshot, dates: &dyn DateText) -> Row {
    let step = task.content.next_action.as_deref();
    let reminder = task.content.remind_at.filter(|at| *at > snapshot.now);
    let reminder = reminder
        .filter(|_| task.state == TaskState::Open)
        .map(|at| {
            let day = dates.day(local_date(at, snapshot));
            strings::reminder(&strings::at_time(&day, &dates.time(at)))
        });
    Row {
        id: Some(RowId::Task(task.id)),
        title: task.content.title.as_str().to_owned(),
        subtitle: join([
            Some(facts(task, snapshot, dates)),
            step.map(strings::first_step),
            reminder,
            project_title(task.content.project, snapshot),
        ]),
        actions: &[],
    }
}

fn single_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Proposed title and notes for a captured text. Long or multi-line captures
/// keep everything in the notes, so converting never truncates them.
pub fn conversion_proposal(text: &str) -> (String, String) {
    let text = text.trim();
    let first = text.lines().next().unwrap_or_default().trim();
    if first == text && text.chars().count() <= Title::MAX_CHARS {
        return (text.to_owned(), String::new());
    }
    let title = first.chars().take(Title::MAX_CHARS).collect();
    (title, text.to_owned())
}

/// Text left in the capture field once `saved` is committed: whatever was
/// typed while it was being written.
pub fn remaining_draft(current: &str, saved: &str) -> String {
    current.strip_prefix(saved).unwrap_or(current).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, NaiveTime, TimeZone, Utc};
    use ritmo_app::Today;
    use ritmo_core::{
        Capacity, CapturedText, Estimate, EventDraft, FocusId, LocalDay, NoteDraft, PlanMode,
        PlanningInput, ProjectDraft, RoutineDraft, TaskDraft, propose,
    };

    struct Iso;
    impl DateText for Iso {
        fn day(&self, date: NaiveDate) -> String {
            date.to_string()
        }
        fn long_day(&self, date: NaiveDate) -> String {
            date.format("%A %d").to_string()
        }
        fn time(&self, at: Timestamp) -> String {
            let local = at.with_timezone(&chrono_tz::Europe::Madrid);
            local.format("%H:%M").to_string()
        }
    }

    fn now() -> Timestamp {
        Utc.with_ymd_and_hms(2026, 12, 28, 10, 0, 0).unwrap()
    }

    fn task(title: &str, due_in: Option<i64>, age: i64) -> Task {
        let draft = TaskDraft {
            due: due_in.map(|days| {
                let day = LocalDay {
                    date: NaiveDate::from_ymd_opt(2026, 12, 28).unwrap() + Duration::days(days),
                    timezone: chrono_tz::Europe::Madrid,
                };
                day.into()
            }),
            ..TaskDraft::titled(Title::new(title).unwrap())
        };
        Task::create(TaskId::random(), draft, now() - Duration::minutes(age))
    }

    fn snapshot(tasks: Vec<Task>, inbox: Vec<InboxItem>) -> Snapshot {
        planned(tasks, inbox, None)
    }

    fn planned(tasks: Vec<Task>, inbox: Vec<InboxItem>, plan: Option<DailyPlan>) -> Snapshot {
        let capacity = Capacity::from_minutes(60).unwrap();
        let kept: Vec<TaskId> = plan.iter().flat_map(DailyPlan::selected).collect();
        let proposal = propose(&PlanningInput {
            now: now(),
            timezone: chrono_tz::Europe::Madrid,
            capacity,
            mode: PlanMode::Normal,
            hours: None,
            tasks: &tasks,
            events: &[],
            on_hold: &[],
            kept: &kept,
            excluded: &[],
            suggest: plan.is_none(),
        });
        Snapshot {
            now: now(),
            inbox,
            tasks,
            events: vec![],
            notes: vec![],
            projects: vec![],
            routines: vec![],
            records: vec![],
            focus: None,
            last_review: None,
            today: Today {
                date: now().date_naive(),
                timezone: chrono_tz::Europe::Madrid,
                capacity,
                mode: PlanMode::Normal,
                hours: None,
                plan,
                proposal,
                returning: false,
            },
            undo: None,
        }
    }

    fn plan(tasks: &[TaskId]) -> DailyPlan {
        let mut plan = DailyPlan {
            date: now().date_naive(),
            timezone: chrono_tz::Europe::Madrid,
            mode: PlanMode::Normal,
            capacity: Capacity::from_minutes(60).unwrap(),
            hours: None,
            items: vec![],
            updated_at: now(),
            revision: 1,
        };
        for task in tasks {
            plan.add(*task).unwrap();
        }
        plan
    }

    fn show(snapshot: &Snapshot, section: Section, filter: usize) -> Screen {
        let view = View {
            section,
            filter,
            day: None,
            project: None,
            notice: None,
            query: "",
        };
        screen(snapshot, view, &Iso)
    }

    /// An event of the 28th, by the clock of Madrid.
    fn event(title: &str, from: f64, to: f64, kind: EventKind) -> CalendarEvent {
        let at = |hour: f64| now() + Duration::minutes(((hour - 11.0) * 60.0) as i64);
        let draft = EventDraft {
            title: Title::new(title).unwrap(),
            span: TimeSpan::new(at(from), at(to)).unwrap(),
            timezone: chrono_tz::Europe::Madrid,
            kind,
            details: String::new(),
            remind_minutes: None,
            repeat: None,
        };
        CalendarEvent::create(EventId::random(), draft, now())
    }

    fn titles(screen: &Screen) -> Vec<&str> {
        screen.rows.iter().map(|row| row.title.as_str()).collect()
    }

    #[test]
    fn open_tasks_are_ordered_by_deadline_then_age() {
        let done = task("done", Some(0), 9).complete(now()).unwrap();
        let tasks = vec![
            task("new", None, 1),
            task("old", None, 5),
            task("tomorrow", Some(1), 1),
            task("overdue", Some(-2), 1),
            done,
        ];
        let screen = show(&snapshot(tasks, vec![]), Section::Tasks, 0);
        assert_eq!(titles(&screen), ["overdue", "tomorrow", "old", "new"]);
        assert_eq!(screen.rows[0].subtitle, "was due on 2026-12-26");
        assert_eq!(screen.rows[1].subtitle, "due tomorrow");
        assert_eq!(screen.rows[2].subtitle, "");
    }

    #[test]
    fn subtitle_joins_the_facts_and_the_first_step() {
        let mut t = task("a", Some(0), 0);
        t.content.estimate = Some(Estimate::from_minutes(10).unwrap());
        t.content.next_action = Some("Open".into());
        t.content.important = true;
        let snapshot = snapshot(vec![t], vec![]);
        assert_eq!(
            task_row(&snapshot.tasks[0], &snapshot, &Iso).subtitle,
            "due today · important · 10 min · First step: Open"
        );
    }

    #[test]
    fn without_a_plan_today_shows_a_proposal_with_its_reasons() {
        let mut long = task("long", Some(0), 1);
        long.content.estimate = Some(Estimate::from_minutes(300).unwrap());
        let tasks = vec![task("loose", None, 1), task("overdue", Some(-1), 1), long];
        let screen = show(&snapshot(tasks, vec![]), Section::Today, 0);
        assert_eq!(
            titles(&screen),
            [
                strings::SUGGESTIONS,
                "overdue",
                "loose",
                strings::ATTENTION,
                "long"
            ]
        );
        assert_eq!(screen.rows[0].id, None);
        assert_eq!(screen.rows[2].subtitle, "15 min assumed · fits today");
        assert_eq!(
            screen.rows[4].subtitle,
            "due today · 300 min · does not fit in today’s time"
        );
        let card = screen.card.unwrap();
        assert_eq!(card.title, "2 tasks · 30 min");
        assert_eq!(card.buttons, [CardButton::UsePlan, CardButton::Adjust]);
    }

    #[test]
    fn with_a_plan_there_is_one_next_action() {
        let mut first = task("Pay", None, 1);
        first.content.next_action = Some("Open the bill".into());
        let second = task("Write", None, 1);
        let overdue = task("overdue", Some(-1), 1);
        let plan = plan(&[first.id, second.id]);
        let id = first.id;
        let snapshot = planned(vec![second, first, overdue], vec![], Some(plan));
        let screen = show(&snapshot, Section::Today, 0);
        let card = screen.card.clone().unwrap();
        assert_eq!(
            (card.label, card.title.as_str(), card.text.as_str()),
            (strings::NEXT_ACTION, "Open the bill", "Pay")
        );
        assert!(
            card.buttons
                .contains(&CardButton::Task(Action::Complete, id))
        );
        assert_eq!(
            titles(&screen),
            [
                "Your priorities (2 of 3)",
                "Pay",
                "Write",
                strings::ATTENTION,
                "overdue"
            ]
        );
    }

    #[test]
    fn focusing_hides_the_rest_but_never_what_is_overdue() {
        let first = task("Pay", None, 1);
        let late = task("Late", Some(-1), 1);
        let hidden = task("Hidden", None, 1);
        let left_out = task("Left out", Some(-2), 1);
        let plan = plan(&[first.id, late.id, hidden.id]);
        let id = first.id;
        let tasks = vec![first, late, hidden, left_out];
        let mut snapshot = planned(tasks, vec![], Some(plan));
        let quarter = Estimate::from_minutes(15).ok();
        let session = FocusSession::start(FocusId::random(), Some(id), quarter, now());
        snapshot.focus = Some(session.beat(now() + Duration::seconds(125)));
        let screen = show(&snapshot, Section::Today, 0);
        assert_eq!(
            titles(&screen),
            [
                "Your priorities (1 of 3)",
                "Late",
                strings::ATTENTION,
                "Left out"
            ]
        );
        let card = screen.card.unwrap();
        assert_eq!(
            (card.label, card.title.as_str(), card.text.as_str()),
            (strings::FOCUSING, "Pay", "2 of 15 min")
        );
        assert_eq!(notices(&snapshot, &Iso).len(), 1);

        // Once paused, everything is back and there is no alarm.
        snapshot.focus = Some(session.interrupt());
        let screen = show(&snapshot, Section::Today, 0);
        assert!(titles(&screen).contains(&"Hidden"));
        let card = screen.card.unwrap();
        assert_eq!(card.label, strings::FOCUS_INTERRUPTED);
        assert_eq!(card.buttons[0], CardButton::Resume);
        assert!(notices(&snapshot, &Iso).is_empty());
    }

    #[test]
    fn the_review_gathers_the_week_and_can_be_empty() {
        let mut waiting = task("Waiting", None, 1);
        waiting.content.waiting_for = Some("Ana".into());
        let tasks = vec![
            task("Late", Some(-1), 1),
            task("Far", Some(20), 1),
            waiting,
            task("Quiet", None, 1),
        ];
        let mut snapshot = snapshot(tasks, vec![]);
        let draft = ProjectDraft {
            title: Title::new("House").unwrap(),
            outcome: None,
            state: ProjectState::Active,
        };
        snapshot.projects = vec![Project::create(ProjectId::random(), draft, now())];
        let screen = show(&snapshot, Section::Review, 0);
        assert_eq!(
            titles(&screen),
            [
                strings::REVIEW_DUE,
                "Late",
                strings::REVIEW_PROJECTS,
                "House",
                strings::REVIEW_WAITING,
                "Waiting"
            ]
        );
        let empty = show(&planned(vec![], vec![], None), Section::Review, 0);
        assert!(empty.rows.is_empty());
        assert_eq!(empty.caption, strings::REVIEW_CAPTION);
    }

    #[test]
    fn search_finds_every_kind_in_any_state() {
        let mut noted = task("Call", None, 1);
        noted.content.details = "Ask Íñigo about the KEYS".into();
        let done = task("Keys copied", None, 1).complete(now()).unwrap();
        let gone = task("Old keys", None, 1).archive(now()).unwrap();
        let tasks = vec![noted, done, gone, task("Other", None, 1)];
        let entry = CapturedText::new("keys?").unwrap();
        let entry = InboxItem::capture(InboxItemId::random(), entry, now());
        let mut snapshot = snapshot(tasks, vec![entry]);
        snapshot.events = vec![event("Get the keys", 12.0, 13.0, EventKind::Fixed)];
        let find = |query| {
            let view = View {
                section: Section::Search,
                filter: 0,
                day: None,
                project: None,
                notice: None,
                query,
            };
            screen(&snapshot, view, &Iso)
        };
        let keys = find("keys");
        assert_eq!(
            titles(&keys),
            [
                strings::TASKS,
                "Call",
                "Keys copied",
                "Old keys",
                strings::INBOX,
                "keys?",
                strings::AGENDA,
                "Get the keys"
            ]
        );
        assert_eq!(keys.caption, "5 results");
        // It can be recovered from here.
        assert_eq!(keys.rows[3].actions, [Action::Unarchive]);
        assert!(keys.rows[3].subtitle.starts_with(strings::IS_ARCHIVED));
        assert_eq!(titles(&find("inigo keys")), [strings::TASKS, "Call"]);
        assert_eq!(find("nothing").empty, strings::NOTHING_FOUND);
        assert_eq!(find(" ").empty, strings::EMPTY_SEARCH);
    }

    #[test]
    fn an_appointment_that_repeats_is_listed_each_time() {
        let mut class = event("Class", 12.0, 13.0, EventKind::Fixed);
        let first = class.date();
        class.content.repeat = Some(ritmo_core::Repeat {
            every: ritmo_core::Every::Day,
            until: Some(first + Duration::days(3)),
            skipped: vec![first + Duration::days(1)],
        });
        let id = class.id;
        let mut snapshot = snapshot(vec![], vec![]);
        snapshot.events = vec![class];
        let show = |section, query| {
            let view = View {
                section,
                filter: usize::from(section == Section::Agenda),
                day: None,
                project: None,
                notice: None,
                query,
            };
            screen(&snapshot, view, &Iso)
        };
        let week = show(Section::Agenda, "");
        let rows: Vec<_> = week.rows.iter().filter_map(|row| row.id).collect();
        let on = |days| RowId::EventOn(id, first + Duration::days(days));
        assert_eq!(rows, [on(0), on(2), on(3)]);
        assert_eq!(week.rows[1].actions, REPEATED_ACTIONS);
        assert!(
            week.rows[1]
                .subtitle
                .contains(strings::every(ritmo_core::Every::Day))
        );
        // Search shows it once, as a whole.
        let found = show(Section::Search, "class");
        assert_eq!(found.rows[1].id, Some(RowId::Event(id)));
        assert_eq!(found.rows.len(), 2);
    }

    #[test]
    fn an_empty_today_has_no_card() {
        let screen = show(&snapshot(vec![], vec![]), Section::Today, 0);
        assert!(screen.card.is_none() && screen.rows.is_empty());
    }

    #[test]
    fn a_finished_plan_does_not_ask_for_more() {
        let done = task("a", None, 1);
        let mut plan = plan(&[done.id]);
        plan.mark(done.id, PlanItemState::Done);
        let done = done.complete(now()).unwrap();
        let screen = show(&planned(vec![done], vec![], Some(plan)), Section::Today, 0);
        assert_eq!(screen.card.unwrap().title, strings::NOTHING_LEFT);
        assert_eq!(screen.rows[1].subtitle, strings::DONE);
    }

    #[test]
    fn every_record_is_reachable_from_some_filter() {
        let open = task("open", None, 0);
        let done = task("done", None, 0).complete(now()).unwrap();
        let archived = task("archived", None, 0).archive(now()).unwrap();
        let snapshot = snapshot(vec![open, done, archived], vec![]);
        let shown: Vec<_> = (0..Section::Tasks.filters().len())
            .map(|f| titles(&show(&snapshot, Section::Tasks, f)).join(","))
            .collect();
        assert_eq!(shown, ["open", "done", "archived"]);
    }

    #[test]
    fn inbox_counts_and_lists_only_pending_entries() {
        let text = CapturedText::new("a\n  b").unwrap();
        let item = InboxItem::capture(InboxItemId::random(), text, now());
        let archived = InboxItem {
            id: InboxItemId::random(),
            ..item.clone()
        }
        .archive(now())
        .unwrap();
        let snapshot = snapshot(vec![], vec![item, archived]);
        assert_eq!(pending_count(&snapshot), 1);
        let pending = show(&snapshot, Section::Inbox, 0);
        assert_eq!(titles(&pending), ["a b"]);
        assert_eq!(show(&snapshot, Section::Inbox, 1).rows.len(), 1);
    }

    #[test]
    fn long_captures_are_never_truncated_by_the_proposal() {
        assert_eq!(conversion_proposal(" Pay "), ("Pay".into(), String::new()));
        let two_lines = "Pay\nthe electricity";
        assert_eq!(
            conversion_proposal(two_lines),
            ("Pay".into(), two_lines.into())
        );
        let long = "ñ".repeat(Title::MAX_CHARS + 1);
        let (title, notes) = conversion_proposal(&long);
        assert!(Title::new(&title).is_ok());
        assert_eq!(notes, long);
    }

    #[test]
    fn typing_during_a_save_is_kept() {
        assert_eq!(remaining_draft("one", "one"), "");
        assert_eq!(remaining_draft("one two", "one"), " two");
        assert_eq!(remaining_draft("another thing", "one"), "another thing");
    }

    #[test]
    fn the_agenda_lists_a_day_or_a_week() {
        let fixed = EventKind::Fixed;
        let mut snapshot = snapshot(vec![], vec![]);
        snapshot.events = vec![
            event("night", -1.0, 1.0, fixed),
            event("meeting", 12.0, 13.0, fixed),
            event("call", 12.5, 13.5, fixed),
            event("block", 16.0, 17.0, EventKind::Planned(None)),
            event("friday", 24.0 * 4.0 + 9.0, 24.0 * 4.0 + 10.0, fixed),
            event("gone", 12.0, 13.0, fixed).archive(now()).unwrap(),
        ];
        let day = show(&snapshot, Section::Agenda, 0);
        assert_eq!(day.caption, "Monday 28");
        assert_eq!(titles(&day), ["night", "meeting", "call", "block"]);
        let subtitles: Vec<_> = day.rows.iter().map(|r| r.subtitle.as_str()).collect();
        assert_eq!(
            subtitles,
            [
                "2026-12-27 at 23:00 – 2026-12-28 at 01:00 · appointment",
                "12:00–13:00 · appointment · overlaps “call”",
                "12:30–13:30 · appointment · overlaps “meeting”",
                "16:00–17:00 · time block",
            ]
        );
        let week = show(&snapshot, Section::Agenda, 1);
        assert_eq!(week.caption, "2026-12-28 – 2027-01-03");
        assert_eq!(week.rows[0].title, "Monday 28");
        assert_eq!(titles(&week)[5..], ["Friday 01", "friday"]);
        assert_eq!(titles(&show(&snapshot, Section::Agenda, 2)), ["gone"]);

        let tomorrow = View {
            section: Section::Agenda,
            filter: 0,
            day: NaiveDate::from_ymd_opt(2026, 12, 29),
            project: None,
            notice: None,
            query: "",
        };
        let empty = screen(&snapshot, tomorrow, &Iso);
        assert!(empty.rows.is_empty() && empty.empty == strings::EMPTY_DAY);
    }

    #[test]
    fn projects_say_their_next_step_and_open_to_their_contents() {
        let draft = |title: &str, state| ProjectDraft {
            title: Title::new(title).unwrap(),
            outcome: None,
            state,
        };
        let project =
            |title, state| Project::create(ProjectId::random(), draft(title, state), now());
        let house = project("House", ProjectState::Active);
        let id = house.id;
        let mut first = task("Call", Some(1), 0);
        first.content.project = Some(id);
        first.content.next_action = Some("Find the number".into());
        let mut done = task("Search", None, 0).complete(now()).unwrap();
        done.content.project = Some(id);
        let mut snapshot = snapshot(vec![first, done, task("Other", None, 0)], vec![]);
        snapshot.projects = vec![
            house,
            project("Garden", ProjectState::Active),
            project("Boat", ProjectState::OnHold),
        ];
        let note = |body: &str, project| NoteDraft {
            title: None,
            body: CapturedText::new(body).unwrap(),
            project,
        };
        snapshot.notes = vec![
            Note::create(NoteId::random(), note("Plans\n of it", Some(id)), now()),
            Note::create(NoteId::random(), note("Loose", None), now()),
        ];
        let list = show(&snapshot, Section::Projects, 0);
        assert_eq!(titles(&list), ["House", "Garden"]);
        assert_eq!(list.rows[0].subtitle, "next: Find the number · 1 open task");
        assert_eq!(list.rows[1].subtitle, strings::NO_NEXT_STEP);
        assert_eq!(titles(&show(&snapshot, Section::Projects, 1)), ["Boat"]);
        let view = View {
            section: Section::Projects,
            filter: 0,
            day: None,
            project: Some(id),
            notice: None,
            query: "",
        };
        let open = screen(&snapshot, view, &Iso);
        assert_eq!(open.heading.as_deref(), Some("House"));
        assert_eq!(
            titles(&open),
            [
                "Open tasks",
                "Call",
                "Notes",
                "Plans of it",
                "Done",
                "Search"
            ]
        );
        assert!(!open.rows[3].subtitle.contains("House"));
        let all = show(&snapshot, Section::Notes, 0);
        assert_eq!(all.rows.len(), 2);
        assert!(all.rows.iter().any(|r| r.subtitle.contains("in “House”")));
    }

    #[test]
    fn routines_are_only_those_of_today_and_never_overdue() {
        let mut snapshot = snapshot(vec![], vec![]);
        let today = snapshot.today.date;
        let routine = |cue: &str, weekdays, hour: Option<u32>| {
            let draft = RoutineDraft {
                cue: Title::new(cue).unwrap(),
                action: Title::new("Act").unwrap(),
                minimum: None,
                weekdays,
                time: hour.and_then(|hour| NaiveTime::from_hms_opt(hour, 0, 0)),
                remind: hour.is_some(),
                active: true,
            };
            Routine::create(RoutineId::random(), draft, now() - Duration::days(30))
        };
        let other = Weekdays::new([today.weekday().succ()]).unwrap();
        snapshot.routines = vec![
            routine("Lunch", Weekdays::ALL, None),
            routine("Wake up", Weekdays::ALL, Some(7)),
            routine("Tomorrow", other, None),
        ];
        let lunch = snapshot.routines[0].id;
        snapshot.records = vec![
            RoutineRecord {
                routine: snapshot.routines[1].id,
                date: today - Duration::days(1),
                mark: RoutineMark::Skipped,
                recorded_at: now(),
            },
            RoutineRecord {
                routine: lunch,
                date: today,
                mark: RoutineMark::Skipped,
                recorded_at: now(),
            },
        ];
        let screen = show(&snapshot, Section::Today, 0);
        assert_eq!(
            titles(&screen),
            ["Routines", "Wake up → Act", "Lunch → Act"]
        );
        // Four hours late and skipped yesterday: neither is held against them.
        assert_eq!(screen.rows[1].subtitle, "around 07:00");
        assert_eq!(screen.rows[2].subtitle, strings::SKIPPED);
        assert_eq!(show(&snapshot, Section::Routines, 0).rows.len(), 3);

        // Every day of the week but no more than one per day.
        let notices = notices(&snapshot, &Iso);
        assert_eq!(notices.len(), 7);
        assert_eq!(notices[0].title, "Act");
        assert_eq!(notices[0].body, "Wake up");
    }

    #[test]
    fn reminders_that_will_not_arrive_are_announced() {
        let snapshot = snapshot(vec![], vec![]);
        for section in [Section::Today, Section::Routines] {
            let view = View {
                section,
                filter: 0,
                day: None,
                project: None,
                notice: Some(strings::REMINDERS_DENIED),
                query: "",
            };
            let screen = screen(&snapshot, view, &Iso);
            assert_eq!(screen.caption, strings::REMINDERS_DENIED);
        }
    }

    #[test]
    fn today_shows_what_is_left_of_the_agenda() {
        let mut snapshot = snapshot(vec![], vec![]);
        let kind = EventKind::Fixed;
        snapshot.events = vec![
            event("past", 9.0, 10.0, kind),
            event("ongoing", 10.5, 11.5, kind),
            event("later", 20.0, 21.0, kind),
            event("tomorrow", 33.0, 34.0, kind),
        ];
        assert_eq!(
            titles(&show(&snapshot, Section::Today, 0)),
            [strings::TODAY_AGENDA, "ongoing", "later"]
        );
    }

    #[test]
    fn a_reserved_time_is_not_a_suggestion() {
        let task = task("a", None, 0);
        let block = event("a", 15.0, 16.0, EventKind::Planned(Some(task.id)));
        let mut snapshot = snapshot(vec![task], vec![]);
        let slot = block.content.span;
        snapshot.today.proposal.suggestions[0].slot = Some(slot);
        let text = |snapshot: &Snapshot| {
            slot_text(&snapshot.today.proposal.suggestions[0], snapshot, &Iso).unwrap()
        };
        assert_eq!(text(&snapshot), "could be 15:00–16:00");
        snapshot.events = vec![block];
        assert_eq!(text(&snapshot), "reserved 15:00–16:00");
    }

    #[test]
    fn timed_deadlines_say_their_time() {
        let mut text = Vec::new();
        for (days, hour) in [(0, 10), (0, 18), (1, 9), (3, 9)] {
            let mut t = task("a", Some(days), 0);
            if let Some(due) = &mut t.content.due {
                due.time = NaiveTime::from_hms_opt(hour, 0, 0);
            }
            let snapshot = snapshot(vec![t], vec![]);
            text.push(facts(&snapshot.tasks[0], &snapshot, &Iso));
        }
        assert_eq!(
            text,
            [
                "was due on 2026-12-28 at 10:00",
                "due today at 18:00",
                "due tomorrow at 09:00",
                "due on 2026-12-31 at 09:00",
            ]
        );
    }

    #[test]
    fn the_proposal_explains_what_happens_with_the_agenda() {
        let text = strings::proposal_text(120, 72, 1, Some(90), 60);
        assert!(text.contains("90 free in your work hours") && text.contains("1 task does"));
        assert!(strings::proposal_text(120, 96, 0, None, 60).contains("60 min in your agenda"));
        assert!(!strings::proposal_text(120, 96, 0, None, 0).contains("agenda"));
    }
}
