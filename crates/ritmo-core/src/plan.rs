//! Daily plan and deterministic planner.
//!
//! The numbers and the ranking are product hypotheses, not scientific facts:
//! see `docs/EVIDENCIA.md`.

use std::cmp::Reverse;

use chrono::{Duration, NaiveDate};
use chrono_tz::Tz;

use crate::{
    CalendarEvent, DomainError, ProjectId, Revision, Task, TaskId, TaskState, TimeSpan, Timestamp,
    WorkHours,
};

/// Used, and labelled as provisional, when a task has no estimate.
pub const PROVISIONAL_MINUTES: u16 = 15;
/// Part of the declared time that is left unplanned.
pub const RESERVE_PERCENT: u32 = 20;
/// A deadline is "soon" up to this many dates from today.
const SOON_DAYS: i64 = 2;
/// Proposed times start at a multiple of these minutes.
const SLOT_STEP: i64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlanMode {
    #[default]
    Normal,
    /// One optional priority. Deadline warnings stay the same.
    Minimal,
}

impl PlanMode {
    pub fn max_priorities(self) -> usize {
        match self {
            PlanMode::Normal => DailyPlan::MAX_PRIORITIES,
            PlanMode::Minimal => 1,
        }
    }
}

/// Minutes the user has for tasks in a day. Zero is valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capacity(u16);

impl Capacity {
    pub const MAX_MINUTES: u16 = 24 * 60;

    pub fn from_minutes(minutes: u32) -> Result<Self, DomainError> {
        match u16::try_from(minutes) {
            Ok(m) if m <= Self::MAX_MINUTES => Ok(Self(m)),
            _ => Err(DomainError::CapacityOutOfRange {
                max: Self::MAX_MINUTES,
            }),
        }
    }

    pub fn minutes(self) -> u16 {
        self.0
    }
}

/// What can be planned once the reserve is set aside, rounded down.
fn usable(minutes: u16) -> u16 {
    let usable = u32::from(minutes) * (100 - RESERVE_PERCENT) / 100;
    u16::try_from(usable).unwrap_or(minutes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanItemState {
    Selected,
    Done,
    /// Taken out by the user: not suggested again that day.
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanItem {
    pub task: TaskId,
    pub state: PlanItemState,
    /// Chosen or moved by the user: a new proposal never replaces it.
    pub manual: bool,
}

/// What the user decided for one calendar date. A task appears at most once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyPlan {
    pub date: NaiveDate,
    pub timezone: Tz,
    pub mode: PlanMode,
    pub capacity: Capacity,
    /// When tasks can be done. Without them, only the capacity counts.
    pub hours: Option<WorkHours>,
    /// In the order chosen by the user.
    pub items: Vec<PlanItem>,
    pub updated_at: Timestamp,
    pub revision: Revision,
}

impl DailyPlan {
    pub const MAX_PRIORITIES: usize = 3;

    /// Tasks still to be done, in order.
    pub fn selected(&self) -> impl Iterator<Item = TaskId> + '_ {
        self.in_state(PlanItemState::Selected)
    }

    pub fn in_state(&self, state: PlanItemState) -> impl Iterator<Item = TaskId> + '_ {
        let matching = move |item: &&PlanItem| item.state == state;
        self.items.iter().filter(matching).map(|item| item.task)
    }

    fn position(&self, task: TaskId) -> Option<usize> {
        self.items.iter().position(|item| item.task == task)
    }

    /// Adds a task by explicit decision of the user.
    pub fn add(&mut self, task: TaskId) -> Result<(), DomainError> {
        if self.selected().any(|id| id == task) {
            return Ok(());
        }
        if self.selected().count() >= Self::MAX_PRIORITIES {
            return Err(DomainError::PlanFull {
                max: Self::MAX_PRIORITIES,
            });
        }
        self.items.retain(|item| item.task != task);
        self.items.push(PlanItem {
            task,
            state: PlanItemState::Selected,
            manual: true,
        });
        Ok(())
    }

    /// Changes the state of a selected task. Returns false if there was none.
    pub fn mark(&mut self, task: TaskId, state: PlanItemState) -> bool {
        match self.position(task) {
            Some(at) if self.items[at].state == PlanItemState::Selected => {
                self.items[at].state = state;
                true
            }
            _ => false,
        }
    }

    /// Moves a selected task before the previous selected one.
    pub fn move_up(&mut self, task: TaskId) -> bool {
        let Some(at) = self.position(task) else {
            return false;
        };
        let selected = |item: &PlanItem| item.state == PlanItemState::Selected;
        if !selected(&self.items[at]) {
            return false;
        }
        let Some(previous) = self.items[..at].iter().rposition(selected) else {
            return false;
        };
        let mut item = self.items.remove(at);
        item.manual = true;
        self.items.insert(previous, item);
        true
    }
}

/// Rule that placed a task where it is. Declared from most to least pressing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    Overdue,
    DueToday,
    DueSoon,
    Important,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Suggestion {
    pub task: TaskId,
    pub rank: Rank,
    pub minutes: u16,
    /// `minutes` is a default because the task has no estimate.
    pub provisional: bool,
    /// When it could be done: its reserved block or the first free gap where
    /// it fits whole. Only known if there are work hours.
    pub slot: Option<TimeSpan>,
}

/// Why an obligation is not in the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftOut {
    DoesNotFit,
    /// There is time in total, but not in one piece.
    NoGap,
    /// Every place is taken, or the user removed it.
    NotSelected,
    /// Postponed or waiting for something.
    NotAvailable,
}

/// An obligation the user must be able to see whatever the plan is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attention {
    pub task: TaskId,
    pub rank: Rank,
    /// `None` if it is part of the plan.
    pub left_out: Option<LeftOut>,
}

#[derive(Debug, Clone, Copy)]
pub struct PlanningInput<'a> {
    pub now: Timestamp,
    pub timezone: Tz,
    pub capacity: Capacity,
    pub mode: PlanMode,
    pub hours: Option<WorkHours>,
    pub tasks: &'a [Task],
    pub events: &'a [CalendarEvent],
    /// Projects whose tasks are not to be suggested.
    pub on_hold: &'a [ProjectId],
    /// Already chosen, in order. Always kept, even over budget.
    pub kept: &'a [TaskId],
    /// Not to be suggested.
    pub excluded: &'a [TaskId],
    /// Whether to add suggestions to `kept`.
    pub suggest: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanningProposal {
    pub suggestions: Vec<Suggestion>,
    pub attention: Vec<Attention>,
    /// Available tasks that need more time than is left.
    pub deferred: Vec<TaskId>,
    /// Minutes of appointments and blocks left today, counted once.
    pub booked_minutes: u16,
    /// Minutes left within the work hours, out of appointments and blocks of
    /// tasks that are not in the plan. `None` without work hours.
    pub open_minutes: Option<u16>,
    pub budget: u16,
    /// Budget minus suggestions. Negative if what was kept does not fit.
    pub free_minutes: i32,
}

/// Can be worked on in `today`: not waiting for something nor postponed.
pub fn is_available(task: &Task, today: NaiveDate) -> bool {
    let content = &task.content;
    task.state == TaskState::Open
        && content.waiting_for.is_none()
        && content.not_before.is_none_or(|day| day.date <= today)
}

fn rank(task: &Task, now: Timestamp, timezone: Tz) -> Rank {
    match task.content.due {
        Some(due) if due.is_overdue(now) => Rank::Overdue,
        Some(due) => match due.days_left(now, timezone) {
            ..=0 => Rank::DueToday,
            // A time counts exactly; a whole date, by dates.
            _ if due.time.is_some() && due.expires() <= now + Duration::days(SOON_DAYS) => {
                Rank::DueSoon
            }
            days if due.time.is_none() && days <= SOON_DAYS => Rank::DueSoon,
            _ => by_importance(task),
        },
        None => by_importance(task),
    }
}

fn by_importance(task: &Task) -> Rank {
    if task.content.important {
        Rank::Important
    } else {
        Rank::Other
    }
}

fn minutes(spans: &[TimeSpan]) -> u16 {
    let total: i64 = spans.iter().map(|span| span.duration().num_seconds()).sum();
    u16::try_from(total / 60).unwrap_or(u16::MAX)
}

/// First moment from `now` on that is worth proposing.
fn next_step(now: Timestamp) -> Timestamp {
    let step = SLOT_STEP * 60;
    let past = now.timestamp().rem_euclid(step);
    let exact = past == 0 && now.timestamp_subsec_nanos() == 0;
    let seconds = now.timestamp() - past + if exact { 0 } else { step };
    Timestamp::from_timestamp(seconds, 0).unwrap_or(now)
}

/// What is left of today: its appointments, blocks and work hours.
struct Agenda {
    capacity: Capacity,
    /// `None` without work hours; empty once they are over.
    hours: Option<Vec<TimeSpan>>,
    /// Task each span is reserved for, if any.
    busy: Vec<(TimeSpan, Option<TaskId>)>,
    /// Parts of the work hours nobody has taken yet.
    gaps: Vec<TimeSpan>,
}

impl Agenda {
    fn new(input: &PlanningInput<'_>, today: NaiveDate) -> Self {
        let day = TimeSpan::of_day(today, input.timezone);
        let open = |id| {
            let task = input.tasks.iter().find(|task| task.id == id);
            task.is_some_and(|task| task.state == TaskState::Open)
        };
        let busy: Vec<_> = input
            .events
            .iter()
            // The time reserved for a finished task is free again.
            .filter(|event| event.task().is_none_or(open))
            .flat_map(|event| event.times_in(day))
            .filter_map(|event| {
                let span = event.content.span.clipped_to(&day)?.after(input.now)?;
                Some((span, event.task()))
            })
            .collect();
        let hours = input.hours.map(|hours| {
            let left = hours.on(today, input.timezone);
            let left = left.and_then(|span| span.after(next_step(input.now)));
            left.into_iter().collect::<Vec<_>>()
        });
        let mut agenda = Self {
            capacity: input.capacity,
            hours,
            busy,
            gaps: Vec::new(),
        };
        agenda.gaps = agenda.free(&[]);
        agenda
    }

    /// Work hours out of what is reserved. The blocks of `planned` tasks are
    /// not removed: those tasks already count with their own duration.
    fn free(&self, planned: &[TaskId]) -> Vec<TimeSpan> {
        let busy: Vec<TimeSpan> = self
            .busy
            .iter()
            .filter(|(_, task)| task.is_none_or(|task| !planned.contains(&task)))
            .map(|(span, _)| *span)
            .collect();
        let hours = self.hours.iter().flatten();
        hours.flat_map(|span| span.without(&busy)).collect()
    }

    fn open_minutes(&self, planned: &[TaskId]) -> Option<u16> {
        self.hours.as_ref().map(|_| minutes(&self.free(planned)))
    }

    fn budget(&self, planned: &[TaskId]) -> u16 {
        let capacity = self.capacity.minutes();
        let open = self.open_minutes(planned);
        usable(open.map_or(capacity, |open| open.min(capacity)))
    }

    fn booked_minutes(&self) -> u16 {
        let Some(from) = self.busy.iter().map(|(span, _)| span.start()).min() else {
            return 0;
        };
        let to = self.busy.iter().map(|(span, _)| span.end()).max();
        let Some(whole) = to.and_then(|to| TimeSpan::new(from, to).ok()) else {
            return 0;
        };
        let busy: Vec<TimeSpan> = self.busy.iter().map(|(span, _)| *span).collect();
        minutes(&[whole]).saturating_sub(minutes(&whole.without(&busy)))
    }

    fn slot(&self, task: TaskId, minutes: u16) -> Option<TimeSpan> {
        self.hours.as_ref()?;
        let own = self.busy.iter().filter(|(_, t)| *t == Some(task));
        if let Some(block) = own.map(|(span, _)| *span).min() {
            return Some(block);
        }
        let needed = Duration::minutes(minutes.into());
        let gap = self.gaps.iter().find(|gap| gap.duration() >= needed)?;
        TimeSpan::new(gap.start(), gap.start() + needed).ok()
    }

    fn take(&mut self, slot: TimeSpan) {
        self.gaps = self.gaps.iter().flat_map(|g| g.without(&[slot])).collect();
    }
}

/// Proposes a plan. Pure: changes no task, date, appointment or existing plan.
pub fn propose(input: &PlanningInput<'_>) -> PlanningProposal {
    let today = input.now.with_timezone(&input.timezone).date_naive();
    let mut agenda = Agenda::new(input, today);

    let mut open: Vec<(Rank, &Task)> = input
        .tasks
        .iter()
        .filter(|task| task.state == TaskState::Open)
        .map(|task| (rank(task, input.now, input.timezone), task))
        .collect();
    open.sort_by_key(|(rank, task)| {
        let due = task.content.due.map(|due| due.expires());
        (
            *rank,
            due.is_none(),
            due,
            Reverse(task.content.important),
            task.created_at,
            task.id,
        )
    });

    let mut suggestions: Vec<Suggestion> = Vec::new();
    let mut planned: Vec<TaskId> = Vec::new();
    let mut used = 0_i32;
    let mut choose = |agenda: &mut Agenda, planned: &mut Vec<TaskId>, chosen: Suggestion| {
        if let Some(slot) = chosen.slot {
            agenda.take(slot);
        }
        planned.push(chosen.task);
        suggestions.push(chosen);
        i32::from(chosen.minutes)
    };
    for id in input.kept {
        if let Some((rank, task)) = open.iter().find(|(_, task)| task.id == *id) {
            let chosen = suggestion(*rank, task, &agenda);
            used += choose(&mut agenda, &mut planned, chosen);
        }
    }

    let is_on_hold = |task: &Task| {
        let project = task.content.project;
        project.is_some_and(|id| input.on_hold.contains(&id))
    };
    let mut places = input.mode.max_priorities().saturating_sub(input.kept.len());
    let mut attention = Vec::new();
    let mut deferred = Vec::new();
    for (rank, task) in &open {
        let left_out = if input.kept.contains(&task.id) {
            None
        } else if !is_available(task, today) || is_on_hold(task) {
            Some(LeftOut::NotAvailable)
        } else {
            let candidate = suggestion(*rank, task, &agenda);
            planned.push(task.id);
            let budget = i32::from(agenda.budget(&planned));
            planned.pop();
            if used + i32::from(candidate.minutes) > budget {
                deferred.push(task.id);
                Some(LeftOut::DoesNotFit)
            } else if input.hours.is_some() && candidate.slot.is_none() {
                deferred.push(task.id);
                Some(LeftOut::NoGap)
            } else if !input.suggest || places == 0 || input.excluded.contains(&task.id) {
                Some(LeftOut::NotSelected)
            } else {
                places -= 1;
                used += choose(&mut agenda, &mut planned, candidate);
                None
            }
        };
        // Overdue tasks are always visible; the rest, only if they were left out.
        let visible = match rank {
            Rank::Overdue => true,
            Rank::DueToday => left_out.is_some(),
            Rank::DueSoon => matches!(left_out, Some(LeftOut::DoesNotFit | LeftOut::NoGap)),
            Rank::Important | Rank::Other => false,
        };
        if visible {
            attention.push(Attention {
                task: task.id,
                rank: *rank,
                left_out,
            });
        }
    }
    let budget = agenda.budget(&planned);
    PlanningProposal {
        suggestions,
        attention,
        deferred,
        booked_minutes: agenda.booked_minutes(),
        open_minutes: agenda.open_minutes(&planned),
        budget,
        free_minutes: i32::from(budget) - used,
    }
}

fn suggestion(rank: Rank, task: &Task, agenda: &Agenda) -> Suggestion {
    let estimate = task.content.estimate;
    let minutes = estimate.map_or(PROVISIONAL_MINUTES, |e| e.minutes());
    Suggestion {
        task: task.id,
        rank,
        minutes,
        provisional: estimate.is_none(),
        slot: agenda.slot(task.id, minutes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Due, Estimate, EventDraft, EventId, EventKind, LocalDay, TaskDraft, Title};
    use chrono::{NaiveTime, TimeZone, Utc};
    use chrono_tz::{America::New_York, Europe::Madrid};

    fn now() -> Timestamp {
        Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap()
    }

    fn day(offset: i64) -> LocalDay {
        LocalDay {
            date: NaiveDate::from_ymd_opt(2026, 12, 28).unwrap() + Duration::days(offset),
            timezone: Madrid,
        }
    }

    struct Tasks(Vec<Task>);

    impl Tasks {
        fn add(&mut self, name: &str, change: impl FnOnce(&mut TaskDraft)) -> TaskId {
            let mut draft = TaskDraft::titled(Title::new(name).unwrap());
            change(&mut draft);
            // Each one is a minute newer than the previous.
            let created = now() - Duration::days(1) + Duration::minutes(self.0.len() as i64);
            let task = Task::create(TaskId::random(), draft, created);
            self.0.push(task);
            self.0[self.0.len() - 1].id
        }

        fn input(&self, capacity: u32) -> PlanningInput<'_> {
            PlanningInput {
                now: now(),
                timezone: Madrid,
                capacity: Capacity::from_minutes(capacity).unwrap(),
                mode: PlanMode::Normal,
                hours: None,
                tasks: &self.0,
                events: &[],
                on_hold: &[],
                kept: &[],
                excluded: &[],
                suggest: true,
            }
        }
    }

    fn minutes(m: u32) -> Option<Estimate> {
        Some(Estimate::from_minutes(m).unwrap())
    }

    fn ids(proposal: &PlanningProposal) -> Vec<TaskId> {
        proposal.suggestions.iter().map(|s| s.task).collect()
    }

    /// The example of section 6 of the development plan.
    fn example() -> (Tasks, [TaskId; 4]) {
        let mut tasks = Tasks(vec![]);
        // Created in reverse order, so that age does not explain the result.
        let d = tasks.add("D", |t| t.estimate = minutes(10));
        let c = tasks.add("C", |t| {
            t.estimate = minutes(30);
            t.important = true;
        });
        let b = tasks.add("B", |t| {
            t.estimate = minutes(20);
            t.due = Some(day(0).into());
        });
        let a = tasks.add("A", |t| {
            t.estimate = minutes(15);
            t.due = Some(day(-1).into());
        });
        (tasks, [a, b, c, d])
    }

    #[test]
    fn documented_example_suggests_a_b_d() {
        let (tasks, [a, b, c, d]) = example();
        let proposal = propose(&tasks.input(60));
        assert_eq!(proposal.budget, 48);
        assert_eq!(ids(&proposal), [a, b, d]);
        assert_eq!(proposal.free_minutes, 3);
        assert_eq!(proposal.deferred, [c]);
        let ranks: Vec<_> = proposal.suggestions.iter().map(|s| s.rank).collect();
        assert_eq!(ranks, [Rank::Overdue, Rank::DueToday, Rank::Other]);
        // Overdue tasks are shown even when they are part of the plan.
        assert_eq!(
            proposal.attention,
            [Attention {
                task: a,
                rank: Rank::Overdue,
                left_out: None
            }]
        );
    }

    #[test]
    fn an_obligation_that_does_not_fit_is_a_conflict() {
        let (mut tasks, [_, _, c, _]) = example();
        tasks.0.iter_mut().find(|t| t.id == c).unwrap().content.due = Some(day(0).into());
        let proposal = propose(&tasks.input(60));
        // C goes before B only if it is due earlier or more important: it is important.
        assert_eq!(ids(&proposal)[1], c);
        let conflict = proposal.attention.iter().find(|a| a.rank == Rank::DueToday);
        assert_eq!(conflict.unwrap().left_out, Some(LeftOut::DoesNotFit));
    }

    #[test]
    fn minimal_mode_keeps_warnings() {
        let (tasks, [a, b, ..]) = example();
        let proposal = propose(&PlanningInput {
            mode: PlanMode::Minimal,
            ..tasks.input(60)
        });
        assert_eq!(ids(&proposal), [a]);
        let warned: Vec<_> = proposal.attention.iter().map(|w| w.task).collect();
        assert_eq!(warned, [a, b]);
    }

    #[test]
    fn without_time_nothing_is_suggested_but_overdue_stays_visible() {
        let (tasks, [a, ..]) = example();
        let proposal = propose(&tasks.input(0));
        assert_eq!(proposal.suggestions, []);
        assert_eq!(proposal.attention[0].task, a);
        assert_eq!(proposal.attention[0].left_out, Some(LeftOut::DoesNotFit));
        assert_eq!(proposal.deferred.len(), 4);
    }

    #[test]
    fn a_missing_estimate_is_provisional() {
        let mut tasks = Tasks(vec![]);
        tasks.add("a", |_| {});
        let proposal = propose(&tasks.input(60));
        assert_eq!(proposal.suggestions[0].minutes, PROVISIONAL_MINUTES);
        assert!(proposal.suggestions[0].provisional);
        // 18 minutes of capacity leave 14 usable ones.
        assert_eq!(propose(&tasks.input(18)).suggestions, []);
    }

    #[test]
    fn ties_are_solved_by_importance_age_and_id() {
        let mut tasks = Tasks(vec![]);
        let old = tasks.add("old", |t| t.due = Some(day(1).into()));
        let new = tasks.add("new", |t| t.due = Some(day(1).into()));
        let important = tasks.add("important", |t| {
            t.due = Some(day(1).into());
            t.important = true;
        });
        assert_eq!(ids(&propose(&tasks.input(600))), [important, old, new]);

        let mut twins = Tasks(tasks.0[..1].to_vec());
        twins.0.push(Task {
            id: TaskId::random(),
            ..twins.0[0].clone()
        });
        let mut expected = [twins.0[0].id, twins.0[1].id];
        expected.sort();
        assert_eq!(ids(&propose(&twins.input(600))), expected);
        twins.0.reverse();
        assert_eq!(ids(&propose(&twins.input(600))), expected);
    }

    #[test]
    fn far_deadlines_are_not_urgent() {
        let mut tasks = Tasks(vec![]);
        let far = tasks.add("far", |t| t.due = Some(day(3).into()));
        let important = tasks.add("important", |t| t.important = true);
        let soon = tasks.add("soon", |t| t.due = Some(day(2).into()));
        assert_eq!(ids(&propose(&tasks.input(600))), [soon, important, far]);
    }

    #[test]
    fn waiting_and_postponed_tasks_are_warned_about_but_not_suggested() {
        let mut tasks = Tasks(vec![]);
        let waiting = tasks.add("waiting", |t| {
            t.due = Some(day(-1).into());
            t.waiting_for = Some("the password".into());
        });
        let postponed = tasks.add("postponed", |t| {
            t.due = Some(day(0).into());
            t.not_before = Some(day(1));
        });
        tasks.add("quiet", |t| t.not_before = Some(day(1)));
        let back = tasks.add("back", |t| t.not_before = Some(day(0)));
        let proposal = propose(&tasks.input(600));
        assert_eq!(ids(&proposal), [back]);
        let warned: Vec<_> = proposal.attention.iter().map(|w| w.task).collect();
        assert_eq!(warned, [waiting, postponed]);
        assert!(proposal.deferred.is_empty());
    }

    #[test]
    fn projects_on_hold_are_not_suggested_but_their_deadlines_are_shown() {
        let project = ProjectId::random();
        let mut tasks = Tasks(vec![]);
        let due = tasks.add("due", |t| {
            t.due = Some(day(0).into());
            t.project = Some(project);
        });
        tasks.add("quiet", |t| t.project = Some(project));
        let other = tasks.add("other", |t| t.project = Some(ProjectId::random()));
        let proposal = propose(&PlanningInput {
            on_hold: &[project],
            ..tasks.input(600)
        });
        assert_eq!(ids(&proposal), [other]);
        assert_eq!(proposal.attention[0].task, due);
        assert_eq!(proposal.attention.len(), 1);
    }

    #[test]
    fn finished_tasks_are_ignored() {
        let mut tasks = Tasks(vec![]);
        tasks.add("done", |t| t.due = Some(day(-1).into()));
        tasks.add("archived", |t| t.due = Some(day(-1).into()));
        tasks.0[0] = tasks.0[0].complete(now()).unwrap();
        tasks.0[1] = tasks.0[1].archive(now()).unwrap();
        let proposal = propose(&tasks.input(600));
        assert!(proposal.suggestions.is_empty() && proposal.attention.is_empty());
    }

    #[test]
    fn manual_choices_go_first_even_over_budget() {
        let (tasks, [a, b, c, d]) = example();
        let kept = [c];
        let proposal = propose(&PlanningInput {
            kept: &kept,
            ..tasks.input(60)
        });
        // 48 - 30 leaves 18: A fits, B does not, and then D does not either.
        assert_eq!(ids(&proposal), [c, a]);
        assert!(proposal.deferred.contains(&b) && proposal.deferred.contains(&d));

        let over = propose(&PlanningInput {
            kept: &kept,
            ..tasks.input(20)
        });
        assert_eq!(ids(&over), [c]);
        assert_eq!(over.free_minutes, 16 - 30);
    }

    #[test]
    fn excluded_tasks_are_not_suggested_again() {
        let (tasks, [a, b, _, d]) = example();
        let proposal = propose(&PlanningInput {
            excluded: &[a],
            ..tasks.input(60)
        });
        assert_eq!(ids(&proposal), [b, d]);
        assert_eq!(proposal.attention[0].left_out, Some(LeftOut::NotSelected));
    }

    #[test]
    fn a_saved_plan_does_not_grow_by_itself() {
        let (tasks, [_, b, ..]) = example();
        let proposal = propose(&PlanningInput {
            kept: &[b],
            suggest: false,
            ..tasks.input(600)
        });
        assert_eq!(ids(&proposal), [b]);
    }

    #[test]
    fn postponement_depends_on_the_current_zone() {
        let mut tasks = Tasks(vec![]);
        tasks.add("a", |t| t.not_before = Some(day(1)));
        // 23:30 UTC: already the 29th in Madrid, still the 28th in New York.
        let late = Utc.with_ymd_and_hms(2026, 12, 28, 23, 30, 0).unwrap();
        let count = |timezone| {
            let input = PlanningInput {
                now: late,
                timezone,
                ..tasks.input(60)
            };
            propose(&input).suggestions.len()
        };
        assert_eq!(count(Madrid), 1);
        assert_eq!(count(New_York), 0);
    }

    #[test]
    fn plan_edits() {
        let [a, b, c, d] = std::array::from_fn(|_| TaskId::random());
        let mut plan = DailyPlan {
            date: day(0).date,
            timezone: Madrid,
            mode: PlanMode::Normal,
            capacity: Capacity::from_minutes(60).unwrap(),
            hours: None,
            items: vec![],
            updated_at: now(),
            revision: 1,
        };
        for id in [a, b, c, c] {
            plan.add(id).unwrap();
        }
        assert_eq!(plan.items.len(), 3);
        assert_eq!(plan.add(d), Err(DomainError::PlanFull { max: 3 }));
        assert!(plan.mark(b, PlanItemState::Removed));
        assert!(!plan.mark(b, PlanItemState::Done));
        // C jumps over the removed one.
        assert!(plan.move_up(c));
        assert!(!plan.move_up(c) && !plan.move_up(b) && !plan.move_up(d));
        assert_eq!(plan.selected().collect::<Vec<_>>(), [c, a]);
        plan.add(b).unwrap();
        assert_eq!(plan.selected().collect::<Vec<_>>(), [c, a, b]);
        assert_eq!(plan.items.len(), 3);
    }

    /// 09:00 UTC is 10:00 in Madrid, the "now" of these tests.
    fn at(hour: u32, minute: u32) -> Timestamp {
        Utc.with_ymd_and_hms(2026, 12, 28, hour - 1, minute, 0)
            .unwrap()
    }

    fn event(from: Timestamp, to: Timestamp, kind: EventKind) -> CalendarEvent {
        let draft = EventDraft {
            title: Title::new("event").unwrap(),
            span: TimeSpan::new(from, to).unwrap(),
            timezone: Madrid,
            kind,
            details: String::new(),
            remind_minutes: None,
            repeat: None,
        };
        CalendarEvent::create(EventId::random(), draft, now())
    }

    fn hours(from: u32, to: u32) -> Option<WorkHours> {
        Some(WorkHours::new(from * 60, to * 60).unwrap())
    }

    #[test]
    fn appointments_reduce_the_time_once_even_if_they_overlap() {
        let (tasks, _) = example();
        let events = [
            event(at(11, 0), at(12, 0), EventKind::Fixed),
            event(at(11, 30), at(12, 30), EventKind::Fixed),
            // Outside the hours, another day, archived: they do not count.
            event(at(15, 0), at(16, 0), EventKind::Fixed),
            event(
                at(11, 0) + Duration::days(1),
                at(12, 0) + Duration::days(1),
                EventKind::Fixed,
            ),
            event(at(10, 0), at(14, 0), EventKind::Fixed)
                .archive(now())
                .unwrap(),
        ];
        let input = PlanningInput {
            hours: hours(9, 14),
            events: &events,
            ..tasks.input(600)
        };
        // 10:00 to 14:00 is 240 minutes, minus 90 of appointments.
        let proposal = propose(&input);
        assert_eq!(proposal.open_minutes, Some(150));
        assert_eq!(proposal.budget, 120);
        assert_eq!(proposal.booked_minutes, 90 + 60);
        // The declared time is still the limit when it is smaller.
        let short = propose(&PlanningInput {
            capacity: Capacity::from_minutes(60).unwrap(),
            ..input
        });
        assert_eq!(short.budget, 48);
        // Without hours, appointments are reported but not subtracted.
        let loose = propose(&PlanningInput {
            hours: None,
            ..input
        });
        assert_eq!((loose.budget, loose.booked_minutes), (480, 150));
        assert!(loose.suggestions.iter().all(|s| s.slot.is_none()));
    }

    #[test]
    fn a_repeating_appointment_takes_time_on_each_of_its_dates() {
        let (tasks, _) = example();
        let weeks = Duration::weeks(3);
        let mut class = event(at(11, 0) - weeks, at(12, 0) - weeks, EventKind::Fixed);
        class.content.repeat = Some(crate::Repeat {
            every: crate::Every::Week,
            until: None,
            skipped: vec![],
        });
        let proposal = propose(&PlanningInput {
            hours: hours(9, 14),
            events: std::slice::from_ref(&class),
            ..tasks.input(600)
        });
        assert_eq!(proposal.booked_minutes, 60);
        assert_eq!(proposal.open_minutes, Some(180));
    }

    #[test]
    fn a_task_that_only_fits_in_pieces_is_not_split() {
        let mut tasks = Tasks(vec![]);
        let long = tasks.add("long", |t| {
            t.estimate = minutes(60);
            t.due = Some(day(0).into());
        });
        let short = tasks.add("short", |t| t.estimate = minutes(30));
        // Three gaps of 45 minutes.
        let events = [
            event(at(10, 45), at(11, 0), EventKind::Fixed),
            event(at(11, 45), at(12, 0), EventKind::Fixed),
            event(at(12, 45), at(13, 0), EventKind::Fixed),
        ];
        let proposal = propose(&PlanningInput {
            hours: hours(10, 13),
            events: &events,
            ..tasks.input(600)
        });
        assert_eq!(proposal.budget, 108);
        assert_eq!(ids(&proposal), [short]);
        assert_eq!(proposal.deferred, [long]);
        assert_eq!(proposal.attention[0].left_out, Some(LeftOut::NoGap));
        assert_eq!(
            proposal.suggestions[0].slot,
            TimeSpan::new(at(10, 0), at(10, 30)).ok()
        );
    }

    #[test]
    fn proposed_times_do_not_overlap() {
        let (tasks, _) = example();
        let events = [event(at(10, 20), at(11, 0), EventKind::Fixed)];
        let proposal = propose(&PlanningInput {
            now: at(10, 2),
            hours: hours(9, 18),
            events: &events,
            ..tasks.input(120)
        });
        let slots: Vec<_> = proposal.suggestions.iter().map(|s| s.slot).collect();
        // A (15) starts at the next multiple of five; B (20) and C (30) go after.
        assert_eq!(
            slots,
            [
                TimeSpan::new(at(10, 5), at(10, 20)).ok(),
                TimeSpan::new(at(11, 0), at(11, 20)).ok(),
                TimeSpan::new(at(11, 20), at(11, 50)).ok(),
            ]
        );
    }

    #[test]
    fn a_block_is_not_counted_twice_with_its_task() {
        let mut tasks = Tasks(vec![]);
        let a = tasks.add("a", |t| t.estimate = minutes(60));
        let b = tasks.add("b", |t| t.estimate = minutes(30));
        let block = event(at(12, 0), at(13, 0), EventKind::Planned(Some(a)));
        let events = [block.clone()];
        // 180 minutes: 144 usable if the block belongs to a task of the plan.
        let input = PlanningInput {
            hours: hours(10, 13),
            events: &events,
            ..tasks.input(600)
        };
        let proposal = propose(&input);
        assert_eq!(ids(&proposal), [a, b]);
        assert_eq!(proposal.free_minutes, 144 - 90);
        assert_eq!(proposal.suggestions[0].slot, Some(block.content.span));
        assert_eq!(
            proposal.suggestions[1].slot,
            TimeSpan::new(at(10, 0), at(10, 30)).ok()
        );
        // If the task is not in the plan, its block is time that is taken.
        let without = propose(&PlanningInput {
            excluded: &[a],
            ..input
        });
        assert_eq!(ids(&without), [b]);
        assert_eq!(without.budget, 96);
        // And once the task is done, it is free.
        let mut finished = tasks.0.clone();
        finished[0] = finished[0].complete(now()).unwrap();
        let done = propose(&PlanningInput {
            tasks: &finished,
            ..input
        });
        assert_eq!((done.budget, done.booked_minutes), (144, 0));
    }

    #[test]
    fn an_appointment_across_midnight_counts_in_both_days() {
        let tasks = Tasks(vec![]);
        // From 23:00 of the 28th to 01:00 of the 29th.
        let night = [event(
            at(23, 0),
            at(24, 0) + Duration::hours(1),
            EventKind::Fixed,
        )];
        let booked = |now, hours| {
            let input = PlanningInput {
                now,
                hours,
                events: &night,
                ..tasks.input(600)
            };
            let proposal = propose(&input);
            (proposal.booked_minutes, proposal.open_minutes)
        };
        assert_eq!(booked(at(22, 0), hours(20, 24)), (60, Some(60)));
        let next_day = at(24, 0) + Duration::minutes(15);
        assert_eq!(booked(next_day, hours(0, 2)), (45, Some(60)));
    }

    #[test]
    fn hours_are_shorter_the_day_clocks_go_forward() {
        let tasks = Tasks(vec![]);
        let open = |now| {
            let input = PlanningInput {
                now,
                hours: hours(0, 8),
                ..tasks.input(600)
            };
            propose(&input).open_minutes
        };
        let midnight = |m, d, h| Utc.with_ymd_and_hms(2027, m, d, h, 0, 0).unwrap();
        assert_eq!(open(midnight(3, 27, 23)), Some(7 * 60));
        assert_eq!(open(midnight(10, 30, 22)), Some(9 * 60));
    }

    #[test]
    fn once_the_hours_are_over_nothing_is_suggested() {
        let (tasks, [a, ..]) = example();
        let proposal = propose(&PlanningInput {
            hours: hours(7, 10),
            ..tasks.input(60)
        });
        assert_eq!((proposal.budget, proposal.suggestions.len()), (0, 0));
        assert_eq!(proposal.attention[0].task, a);
    }

    #[test]
    fn timed_deadlines_are_ranked_by_their_instant() {
        let mut tasks = Tasks(vec![]);
        let due = |offset, hour| {
            Some(Due {
                day: day(offset),
                time: NaiveTime::from_hms_opt(hour, 0, 0),
            })
        };
        let day_only = tasks.add("day", |t| t.due = Some(day(0).into()));
        let evening = tasks.add("evening", |t| t.due = due(0, 20));
        let late = tasks.add("late", |t| t.due = due(0, 9));
        let within = tasks.add("within 48 h", |t| t.due = due(2, 9));
        let beyond = tasks.add("beyond 48 h", |t| t.due = due(2, 11));
        let input = tasks.input(600);
        let ranked: Vec<_> = tasks
            .0
            .iter()
            .map(|t| (t.id, rank(t, input.now, Madrid)))
            .collect();
        assert_eq!(
            ranked,
            [
                (day_only, Rank::DueToday),
                (evening, Rank::DueToday),
                (late, Rank::Overdue),
                (within, Rank::DueSoon),
                (beyond, Rank::Other),
            ]
        );
        assert_eq!(ids(&propose(&input)), [late, evening, day_only]);
    }
}
