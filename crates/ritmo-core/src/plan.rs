//! Daily plan and deterministic planner.
//!
//! The numbers and the ranking are product hypotheses, not scientific facts:
//! see `docs/EVIDENCIA.md`.

use std::cmp::Reverse;

use chrono::NaiveDate;
use chrono_tz::Tz;

use crate::{DomainError, Revision, Task, TaskId, TaskState, Timestamp};

/// Used, and labelled as provisional, when a task has no estimate.
pub const PROVISIONAL_MINUTES: u16 = 15;
/// Part of the declared time that is left unplanned.
pub const RESERVE_PERCENT: u32 = 20;
/// A deadline is "soon" up to this many dates from today.
const SOON_DAYS: i64 = 2;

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

    /// What can be planned once the reserve is set aside, rounded down.
    pub fn budget(self) -> u16 {
        let usable = u32::from(self.0) * (100 - RESERVE_PERCENT) / 100;
        u16::try_from(usable).unwrap_or(self.0)
    }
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
}

/// Why an obligation is not in the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftOut {
    DoesNotFit,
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
    pub tasks: &'a [Task],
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

fn rank(task: &Task, now: Timestamp) -> Rank {
    match task.content.due.map(|due| due.days_left(now)) {
        Some(days) if days < 0 => Rank::Overdue,
        Some(0) => Rank::DueToday,
        Some(days) if days <= SOON_DAYS => Rank::DueSoon,
        _ if task.content.important => Rank::Important,
        _ => Rank::Other,
    }
}

/// Proposes a plan. Pure: changes no task, date or existing plan.
pub fn propose(input: &PlanningInput<'_>) -> PlanningProposal {
    let today = input.now.with_timezone(&input.timezone).date_naive();
    let budget = input.capacity.budget();

    let mut open: Vec<(Rank, &Task)> = input
        .tasks
        .iter()
        .filter(|task| task.state == TaskState::Open)
        .map(|task| (rank(task, input.now), task))
        .collect();
    open.sort_by_key(|(rank, task)| {
        let due = task.content.due.map(|due| due.date);
        (
            *rank,
            due.is_none(),
            due,
            Reverse(task.content.important),
            task.created_at,
            task.id,
        )
    });

    let mut free = i32::from(budget);
    let mut suggestions = Vec::new();
    let mut choose = |rank: Rank, task: &Task, free: &mut i32| {
        let suggestion = suggestion(rank, task);
        *free -= i32::from(suggestion.minutes);
        suggestions.push(suggestion);
    };
    for id in input.kept {
        if let Some((rank, task)) = open.iter().find(|(_, task)| task.id == *id) {
            choose(*rank, task, &mut free);
        }
    }

    let mut places = input.mode.max_priorities().saturating_sub(input.kept.len());
    let mut attention = Vec::new();
    let mut deferred = Vec::new();
    for (rank, task) in &open {
        let left_out = if input.kept.contains(&task.id) {
            None
        } else if !is_available(task, today) {
            Some(LeftOut::NotAvailable)
        } else if i32::from(suggestion(*rank, task).minutes) > free {
            deferred.push(task.id);
            Some(LeftOut::DoesNotFit)
        } else if !input.suggest || places == 0 || input.excluded.contains(&task.id) {
            Some(LeftOut::NotSelected)
        } else {
            places -= 1;
            choose(*rank, task, &mut free);
            None
        };
        // Overdue tasks are always visible; the rest, only if they were left out.
        let visible = match rank {
            Rank::Overdue => true,
            Rank::DueToday => left_out.is_some(),
            Rank::DueSoon => left_out == Some(LeftOut::DoesNotFit),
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
    PlanningProposal {
        suggestions,
        attention,
        deferred,
        budget,
        free_minutes: free,
    }
}

fn suggestion(rank: Rank, task: &Task) -> Suggestion {
    let estimate = task.content.estimate;
    Suggestion {
        task: task.id,
        rank,
        minutes: estimate.map_or(PROVISIONAL_MINUTES, |e| e.minutes()),
        provisional: estimate.is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Estimate, LocalDay, TaskDraft, Title};
    use chrono::{Duration, TimeZone, Utc};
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
                tasks: &self.0,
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
            t.due = Some(day(0));
        });
        let a = tasks.add("A", |t| {
            t.estimate = minutes(15);
            t.due = Some(day(-1));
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
        tasks.0.iter_mut().find(|t| t.id == c).unwrap().content.due = Some(day(0));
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
        let old = tasks.add("old", |t| t.due = Some(day(1)));
        let new = tasks.add("new", |t| t.due = Some(day(1)));
        let important = tasks.add("important", |t| {
            t.due = Some(day(1));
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
        let far = tasks.add("far", |t| t.due = Some(day(3)));
        let important = tasks.add("important", |t| t.important = true);
        let soon = tasks.add("soon", |t| t.due = Some(day(2)));
        assert_eq!(ids(&propose(&tasks.input(600))), [soon, important, far]);
    }

    #[test]
    fn waiting_and_postponed_tasks_are_warned_about_but_not_suggested() {
        let mut tasks = Tasks(vec![]);
        let waiting = tasks.add("waiting", |t| {
            t.due = Some(day(-1));
            t.waiting_for = Some("la contraseña".into());
        });
        let postponed = tasks.add("postponed", |t| {
            t.due = Some(day(0));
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
    fn finished_tasks_are_ignored() {
        let mut tasks = Tasks(vec![]);
        tasks.add("done", |t| t.due = Some(day(-1)));
        tasks.add("archived", |t| t.due = Some(day(-1)));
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
}
