//! Which reminders must be pending, worked out from the data every time.
//!
//! Nothing about them is stored: each one has a key that depends only on what
//! it is for, so scheduling the result again replaces and never repeats.

use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Weekday};
use chrono_tz::Tz;

use crate::{
    CalendarEvent, EventId, FocusId, FocusSession, Routine, RoutineId, RoutineRecord, Task, TaskId,
    TaskState, TimeSpan, Timestamp, local_instant,
};

/// More would not be useful, and systems limit how many can be pending.
const MAX_REMINDERS: usize = 60;
/// How far ahead what cannot be a weekly reminder is scheduled one by one:
/// routines already marked today and appointments that repeat.
const WEEKS_AHEAD: i64 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderSubject {
    Task(TaskId),
    /// The time that starts at that instant.
    Event(EventId, Timestamp),
    Routine(RoutineId),
    /// The planned time of the session ends.
    Focus(FocusId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderTime {
    At(Timestamp),
    /// Every week, by the clock of wherever the user is.
    Weekly(Weekday, NaiveTime),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    pub key: String,
    pub subject: ReminderSubject,
    pub time: ReminderTime,
}

pub struct ReminderInput<'a> {
    pub now: Timestamp,
    pub timezone: Tz,
    pub tasks: &'a [Task],
    pub events: &'a [CalendarEvent],
    pub routines: &'a [Routine],
    pub records: &'a [RoutineRecord],
    pub focus: Option<&'a FocusSession>,
}

/// The next reminders, soonest first. None of them is in the past.
pub fn reminders(input: &ReminderInput<'_>) -> Vec<Reminder> {
    let now = input.now;
    let mut all: Vec<(Timestamp, Reminder)> = Vec::new();
    let mut once = |key: String, subject, at| {
        let time = ReminderTime::At(at);
        all.push((at, Reminder { key, subject, time }));
    };
    for task in input.tasks {
        if let (TaskState::Open, Some(at)) = (task.state, task.content.remind_at) {
            once(
                format!("task:{}", task.id),
                ReminderSubject::Task(task.id),
                at,
            );
        }
    }
    if let Some((session, at)) = input.focus.and_then(|s| Some((s, s.planned_end()?))) {
        once(
            format!("focus:{}", session.id),
            ReminderSubject::Focus(session.id),
            at,
        );
    }
    for event in input.events.iter().filter(|event| !event.archived) {
        let Some(minutes) = event.content.remind_minutes else {
            continue;
        };
        let before = Duration::minutes(minutes.into());
        let mut add = |key, start| {
            let subject = ReminderSubject::Event(event.id, start);
            once(key, subject, start - before);
        };
        if event.content.repeat.is_none() {
            add(format!("event:{}", event.id), event.content.span.start());
            continue;
        }
        let end = now + Duration::weeks(WEEKS_AHEAD) + before;
        let times = TimeSpan::new(now, end).map(|range| event.times_in(range));
        for time in times.unwrap_or_default() {
            let key = format!("event:{}:{}", event.id, time.date());
            add(key, time.content.span.start());
        }
    }
    let today = now.with_timezone(&input.timezone).date_naive();
    for routine in input.routines {
        let content = &routine.content;
        let Some(time) = content.time.filter(|_| content.remind) else {
            continue;
        };
        if routine.archived || !content.active {
            continue;
        }
        let at = |date: NaiveDate| local_instant(date, time, input.timezone);
        let marked = input
            .records
            .iter()
            .any(|record| record.routine == routine.id && record.date == today);
        let subject = ReminderSubject::Routine(routine.id);
        for day in content.weekdays.iter() {
            let key = format!("routine:{}:{day}", routine.id);
            let next = (0..=7)
                .filter_map(|days| today.checked_add_signed(Duration::days(days)))
                .find(|date| date.weekday() == day && at(*date) > now);
            let Some(next) = next else { continue };
            if marked && next == today {
                // Nobody needs to be reminded of what they have already done.
                for week in 1..=WEEKS_AHEAD {
                    if let Some(date) = next.checked_add_signed(Duration::weeks(week)) {
                        let time = ReminderTime::At(at(date));
                        let key = format!("{key}:{week}");
                        all.push((at(date), Reminder { key, subject, time }));
                    }
                }
            } else {
                let time = ReminderTime::Weekly(day, time);
                all.push((at(next), Reminder { key, subject, time }));
            }
        }
    }
    all.retain(|(at, _)| *at > now);
    all.sort_by(|(a, x), (b, y)| (a, &x.key).cmp(&(b, &y.key)));
    all.truncate(MAX_REMINDERS);
    all.into_iter().map(|(_, reminder)| reminder).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EventDraft, EventKind, RoutineDraft, RoutineMark, TaskDraft, TimeSpan, Title, Weekdays,
    };
    use chrono::{TimeZone, Utc};

    const MADRID: Tz = chrono_tz::Europe::Madrid;

    /// Monday, 10:00 in Madrid.
    fn now() -> Timestamp {
        Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap()
    }

    fn list(
        tasks: &[Task],
        events: &[CalendarEvent],
        routines: &[Routine],
        records: &[RoutineRecord],
    ) -> Vec<Reminder> {
        reminders(&ReminderInput {
            now: now(),
            timezone: MADRID,
            tasks,
            events,
            routines,
            records,
            focus: None,
        })
    }

    fn task(remind_at: Timestamp) -> Task {
        let mut draft = TaskDraft::titled(Title::new("Call").unwrap());
        draft.remind_at = Some(remind_at);
        Task::create(TaskId::random(), draft, now())
    }

    fn event(minutes: Option<u16>) -> CalendarEvent {
        let start = now() + Duration::hours(2);
        let draft = EventDraft {
            title: Title::new("Dentist").unwrap(),
            span: TimeSpan::new(start, start + Duration::hours(1)).unwrap(),
            timezone: MADRID,
            kind: EventKind::Fixed,
            details: String::new(),
            remind_minutes: minutes,
            repeat: None,
        };
        CalendarEvent::create(EventId::random(), draft, now())
    }

    fn routine(hour: u32, weekdays: Weekdays) -> Routine {
        let draft = RoutineDraft {
            cue: Title::new("I finish breakfast").unwrap(),
            action: Title::new("review Today").unwrap(),
            minimum: None,
            weekdays,
            time: NaiveTime::from_hms_opt(hour, 0, 0),
            remind: true,
            active: true,
        };
        Routine::create(RoutineId::random(), draft, now())
    }

    #[test]
    fn only_what_is_still_to_come_and_open_is_reminded() {
        let later = now() + Duration::hours(1);
        let open = task(later);
        let tasks = [
            task(now()),
            open.clone(),
            task(later).complete(now()).unwrap(),
            task(later).archive(now()).unwrap(),
        ];
        let events = [
            event(Some(15)),
            event(None),
            event(Some(180)),
            event(Some(15)).archive(now()).unwrap(),
        ];
        let found = list(&tasks, &events, &[], &[]);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].time, ReminderTime::At(later));
        let before = now() + Duration::minutes(105);
        assert_eq!(found[1].time, ReminderTime::At(before));

        // Editing changes the time, not the key: it replaces the old one.
        let mut draft = open.content.clone();
        draft.remind_at = Some(later + Duration::hours(3));
        let edited = open.edit(draft, now()).unwrap();
        let again = list(&[edited], &[], &[], &[]);
        assert_eq!(again[0].key, found[0].key);
        assert_ne!(again[0].time, found[0].time);
    }

    #[test]
    fn an_appointment_that_repeats_is_reminded_each_time() {
        let mut class = event(Some(15));
        let today = class.date();
        class.content.repeat = Some(crate::Repeat {
            every: crate::Every::Week,
            until: None,
            skipped: vec![today + Duration::weeks(1)],
        });
        let found = list(&[], std::slice::from_ref(&class), &[], &[]);
        let first = now() + Duration::minutes(105);
        let times: Vec<_> = found.iter().map(|reminder| reminder.time).collect();
        let at = |weeks| ReminderTime::At(first + Duration::weeks(weeks));
        assert_eq!(times, [at(0), at(2), at(3)]);
        assert_ne!(found[0].key, found[1].key);
    }

    #[test]
    fn a_routine_repeats_on_its_days_unless_it_is_paused() {
        let days = Weekdays::new([Weekday::Mon, Weekday::Tue]).unwrap();
        let eight = routine(8, days);
        let found = list(&[], &[], std::slice::from_ref(&eight), &[]);
        let time = NaiveTime::from_hms_opt(8, 0, 0).unwrap();
        // Today at eight has gone by, so Tuesday comes first.
        assert_eq!(found[0].time, ReminderTime::Weekly(Weekday::Tue, time));
        assert_eq!(found[1].time, ReminderTime::Weekly(Weekday::Mon, time));

        for change in [
            |d: &mut RoutineDraft| d.active = false,
            |d: &mut RoutineDraft| d.remind = false,
            |d: &mut RoutineDraft| d.time = None,
        ] {
            let mut draft = eight.content.clone();
            change(&mut draft);
            let quiet = eight.edit(draft, now()).unwrap();
            assert!(list(&[], &[], &[quiet], &[]).is_empty());
        }
        let archived = eight.archive(now()).unwrap();
        assert!(list(&[], &[], &[archived], &[]).is_empty());
    }

    #[test]
    fn a_routine_already_marked_is_not_reminded_today() {
        let monday = Weekdays::new([Weekday::Mon]).unwrap();
        let evening = routine(20, monday);
        let record = RoutineRecord {
            routine: evening.id,
            date: now().date_naive(),
            mark: RoutineMark::Done,
            recorded_at: now(),
        };
        let found = list(&[], &[], &[evening], &[record]);
        assert_eq!(found.len(), 4);
        let next = Utc.with_ymd_and_hms(2027, 1, 4, 19, 0, 0).unwrap();
        assert_eq!(found[0].time, ReminderTime::At(next));
    }

    #[test]
    fn the_number_of_reminders_is_limited_to_the_soonest() {
        let tasks: Vec<Task> = (1..100)
            .rev()
            .map(|hours| task(now() + Duration::hours(hours)))
            .collect();
        let found = list(&tasks, &[], &[], &[]);
        assert_eq!(found.len(), MAX_REMINDERS);
        let first = now() + Duration::hours(1);
        assert_eq!(found[0].time, ReminderTime::At(first));
    }
}
