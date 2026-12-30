//! Sheets of notes, projects and routines, and the menu to choose a project.

use chrono::{Duration, NaiveTime, Weekday};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAccessibility, NSButton, NSColor, NSControlStateValueOn, NSDatePicker,
    NSDatePickerElementFlags, NSPopUpButton, NSSegmentSwitchTracking, NSSegmentedControl,
    NSTextField, NSTextView, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSArray, NSString, ns_string};
use ritmo_app::Command;
use ritmo_core::{
    CapturedText, Estimate, LocalDay, Note, NoteDraft, NoteId, Project, ProjectDraft, ProjectId,
    ProjectState, Revision, Routine, RoutineDraft, RoutineId, Task, TaskId, Title, Weekdays,
};

use crate::editor::{date_picker, text_area, time_picker};
use crate::sheet::{Frame, checkbox, field, form_grid, text_of};
use crate::window::{activate, spacer, stack};
use crate::{strings, system};

/// Menu with fixed choices. Two of them may have the same name.
pub struct Choice<T> {
    pub popup: Retained<NSPopUpButton>,
    values: Vec<T>,
}

impl<T: Copy + PartialEq> Choice<T> {
    pub fn new(name: &str, options: Vec<(String, T)>, chosen: T, mtm: MainThreadMarker) -> Self {
        let popup = NSPopUpButton::new(mtm);
        popup.setAccessibilityLabel(Some(&NSString::from_str(name)));
        if let Some(menu) = popup.menu() {
            for (title, _) in &options {
                // `addItemWithTitle` of the button would remove duplicates.
                // SAFETY: no action is set.
                unsafe {
                    menu.addItemWithTitle_action_keyEquivalent(
                        &NSString::from_str(title),
                        None,
                        ns_string!(""),
                    );
                }
            }
        }
        let values: Vec<T> = options.into_iter().map(|(_, value)| value).collect();
        if let Some(index) = values.iter().position(|value| *value == chosen) {
            popup.selectItemAtIndex(index as isize);
        }
        Self { popup, values }
    }

    pub fn get(&self) -> Option<T> {
        let index = usize::try_from(self.popup.indexOfSelectedItem()).ok()?;
        self.values.get(index).copied()
    }
}

impl<T: PartialEq> Choice<T> {
    /// Chooses one of the values offered.
    pub fn choose(&self, value: T) {
        if let Some(index) = self.values.iter().position(|other| *other == value) {
            self.popup.selectItemAtIndex(index as isize);
        }
    }
}

impl Choice<Option<u16>> {
    /// Chooses `value`, adding it if it is not one of the usual ones.
    pub fn select(&mut self, value: Option<u16>, name: impl Fn(u16) -> String) {
        let known = self.values.iter().position(|other| *other == value);
        let index = known.unwrap_or_else(|| {
            let title = NSString::from_str(&value.map(name).unwrap_or_default());
            self.popup.addItemWithTitle(&title);
            self.values.push(value);
            self.values.len() - 1
        });
        self.popup.selectItemAtIndex(index as isize);
    }
}

/// Unfinished projects, and `current` whatever its state.
pub fn project_choice(
    projects: &[Project],
    current: Option<ProjectId>,
    mtm: MainThreadMarker,
) -> Choice<Option<ProjectId>> {
    let offered = |project: &&Project| {
        Some(project.id) == current
            || !project.archived && project.content.state != ProjectState::Completed
    };
    let mut options = vec![(strings::NO_PROJECT.to_owned(), None)];
    options.extend(projects.iter().filter(offered).map(|project| {
        let title = project.content.title.as_str().to_owned();
        (title, Some(project.id))
    }));
    Choice::new(strings::FIELD_PROJECT, options, current, mtm)
}

pub struct NoteEditor {
    pub frame: Frame,
    editing: Option<(NoteId, Revision)>,
    title: Retained<NSTextField>,
    pub body: Retained<NSTextView>,
    project: Choice<Option<ProjectId>>,
}

impl NoteEditor {
    /// `project` is the one proposed for a new note.
    pub fn new(
        note: Option<&Note>,
        project: Option<ProjectId>,
        projects: &[Project],
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let title = field(strings::FIELD_EVENT, strings::FIELD_NOTE_TITLE_HINT, mtm);
        let (scroll, body) = text_area(strings::FIELD_NOTE, mtm);
        let project = note.map_or(project, |note| note.content.project);
        let project = project_choice(projects, project, mtm);
        if let Some(note) = note {
            let text = note.content.title.as_ref().map_or("", Title::as_str);
            title.setStringValue(&NSString::from_str(text));
            body.setString(&NSString::from_str(note.content.body.as_str()));
        }
        let grid = form_grid(
            &[
                (strings::FIELD_EVENT, &title as &NSView),
                (strings::FIELD_NOTE, &scroll),
                (strings::FIELD_PROJECT, &project.popup),
            ],
            mtm,
        );
        activate(&[scroll.heightAnchor().constraintEqualToConstant(220.0)]);
        let heading = match note {
            Some(_) => strings::EDITOR_NOTE_EDIT,
            None => strings::EDITOR_NOTE_CREATE,
        };
        let frame = Frame::new(heading, &[&grid], strings::SAVE, target, mtm);
        frame.window.setInitialFirstResponder(Some(&body));
        Self {
            frame,
            editing: note.map(|note| (note.id, note.revision)),
            title,
            body,
            project,
        }
    }

    pub fn command(&self) -> Result<Command, String> {
        let draft = parse_note(
            &text_of(&self.title),
            self.body.string().to_string(),
            self.project.get().flatten(),
        )?;
        Ok(match self.editing {
            Some((id, revision)) => Command::EditNote(id, revision, draft),
            None => Command::CreateNote(draft),
        })
    }
}

fn parse_note(title: &str, body: String, project: Option<ProjectId>) -> Result<NoteDraft, String> {
    let title = (!title.trim().is_empty()).then(|| Title::new(title));
    Ok(NoteDraft {
        title: title.transpose().map_err(|e| strings::domain_error(&e))?,
        body: CapturedText::new(body).map_err(|e| strings::domain_error(&e))?,
        project,
    })
}

pub struct ProjectEditor {
    pub frame: Frame,
    editing: Option<(ProjectId, Revision)>,
    pub title: Retained<NSTextField>,
    outcome: Retained<NSTextField>,
    state: Choice<ProjectState>,
}

impl ProjectEditor {
    pub fn new(project: Option<&Project>, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let title = field(strings::FIELD_PROJECT, strings::FIELD_PROJECT_HINT, mtm);
        let outcome = field(strings::FIELD_OUTCOME, strings::FIELD_OUTCOME_HINT, mtm);
        let states = vec![
            (strings::ACTIVE.to_owned(), ProjectState::Active),
            (strings::ON_HOLD_LONG.to_owned(), ProjectState::OnHold),
            (strings::COMPLETED.to_owned(), ProjectState::Completed),
        ];
        let state = project.map_or(ProjectState::Active, |p| p.content.state);
        let state = Choice::new(strings::FIELD_STATE, states, state, mtm);
        if let Some(project) = project {
            let content = &project.content;
            title.setStringValue(&NSString::from_str(content.title.as_str()));
            let text = content.outcome.as_deref().unwrap_or_default();
            outcome.setStringValue(&NSString::from_str(text));
        }
        let grid = form_grid(
            &[
                (strings::FIELD_PROJECT, &title as &NSView),
                (strings::FIELD_OUTCOME, &outcome),
                (strings::FIELD_STATE, &state.popup),
            ],
            mtm,
        );
        let heading = match project {
            Some(_) => strings::EDITOR_PROJECT_EDIT,
            None => strings::EDITOR_PROJECT_CREATE,
        };
        let frame = Frame::new(heading, &[&grid], strings::SAVE, target, mtm);
        frame.window.setInitialFirstResponder(Some(&title));
        Self {
            frame,
            editing: project.map(|project| (project.id, project.revision)),
            title,
            outcome,
            state,
        }
    }

    pub fn command(&self) -> Result<Command, String> {
        let outcome = text_of(&self.outcome).trim().to_owned();
        let draft = ProjectDraft {
            title: Title::new(&text_of(&self.title)).map_err(|e| strings::domain_error(&e))?,
            outcome: (!outcome.is_empty()).then_some(outcome),
            state: self.state.get().unwrap_or(ProjectState::Active),
        };
        Ok(match self.editing {
            Some((id, revision)) => Command::EditProject(id, revision, draft),
            None => Command::CreateProject(draft),
        })
    }
}

/// Offered in the menu, in minutes. No evidence backs any of them.
const FOCUS_MINUTES: [u16; 6] = [10, 15, 25, 45, 60, 90];
const USUAL_FOCUS: u16 = 25;

/// Asks how long a focus session should be.
/// Until when not to suggest a task.
pub struct PostponeEditor {
    pub frame: Frame,
    task: TaskId,
    pub picker: Retained<NSDatePicker>,
}

impl PostponeEditor {
    pub fn new(task: &Task, tomorrow: LocalDay, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let name = strings::FIELD_POSTPONE;
        let elements = NSDatePickerElementFlags::YearMonthDay;
        let picker = date_picker(name, elements, target, mtm);
        picker.setMinDate(Some(&system::noon(tomorrow.date)));
        // The same day of next week, until the user says otherwise.
        let week = tomorrow.date + Duration::days(6);
        picker.setDateValue(&system::noon(week));
        let wrapping = |text| NSTextField::wrappingLabelWithString(&NSString::from_str(text), mtm);
        let title = wrapping(task.content.title.as_str());
        title.setMaximumNumberOfLines(3);
        let note = wrapping(strings::POSTPONE_NOTE);
        note.setTextColor(Some(&NSColor::secondaryLabelColor()));
        let horizontal = NSUserInterfaceLayoutOrientation::Horizontal;
        let row = stack(horizontal, &[&picker, &spacer(mtm)], mtm);
        let grid = form_grid(&[(name, &row as &NSView)], mtm);
        let views: [&NSView; 3] = [&title, &grid, &note];
        let save = strings::POSTPONE_SAVE;
        let frame = Frame::new(strings::EDITOR_POSTPONE, &views, save, target, mtm);
        frame.window.setInitialFirstResponder(Some(&picker));
        Self {
            frame,
            task: task.id,
            picker,
        }
    }

    pub fn command(&self) -> Result<Command, String> {
        let timezone = system::timezone();
        let date = system::timestamp(&self.picker.dateValue());
        let date = date.with_timezone(&timezone).date_naive();
        Ok(Command::PostponeTask(
            self.task,
            LocalDay { date, timezone },
        ))
    }
}

pub struct FocusEditor {
    pub frame: Frame,
    task: TaskId,
    minutes: Choice<u16>,
}

impl FocusEditor {
    pub fn new(task: &Task, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let options = FOCUS_MINUTES.map(|minutes| (strings::minutes(minutes), minutes));
        let name = strings::FIELD_FOCUS_TIME;
        let minutes = Choice::new(name, options.to_vec(), USUAL_FOCUS, mtm);
        let wrapping = |text| NSTextField::wrappingLabelWithString(&NSString::from_str(text), mtm);
        let title = wrapping(task.content.title.as_str());
        title.setMaximumNumberOfLines(3);
        let note = wrapping(strings::FOCUS_NOTE);
        note.setTextColor(Some(&NSColor::secondaryLabelColor()));
        let horizontal = NSUserInterfaceLayoutOrientation::Horizontal;
        let row = stack(horizontal, &[&minutes.popup, &spacer(mtm)], mtm);
        let grid = form_grid(&[(name, &row as &NSView)], mtm);
        let views: [&NSView; 3] = [&title, &grid, &note];
        let frame = Frame::new(strings::EDITOR_FOCUS, &views, strings::START, target, mtm);
        frame.window.setInitialFirstResponder(Some(&minutes.popup));
        Self {
            frame,
            task: task.id,
            minutes,
        }
    }

    pub fn command(&self) -> Result<Command, String> {
        let minutes = self.minutes.get().unwrap_or(USUAL_FOCUS);
        let planned = Estimate::from_minutes(minutes.into());
        let planned = planned.map_err(|e| strings::domain_error(&e))?;
        Ok(Command::StartFocus(Some(self.task), Some(planned)))
    }
}

/// Weekdays, time and reminder as the form has them.
struct RoutineForm<'a> {
    cue: &'a str,
    action: &'a str,
    minimum: &'a str,
    weekdays: Vec<Weekday>,
    time: Option<NaiveTime>,
    remind: bool,
    active: bool,
}

fn parse_routine(form: RoutineForm<'_>) -> Result<RoutineDraft, String> {
    let title = |text| Title::new(text).map_err(|e| strings::domain_error(&e));
    let minimum = form.minimum.trim();
    if form.remind && form.time.is_none() {
        return Err(strings::REMINDER_NEEDS_TIME.to_owned());
    }
    Ok(RoutineDraft {
        cue: title(form.cue)?,
        action: title(form.action)?,
        minimum: (!minimum.is_empty()).then(|| minimum.to_owned()),
        weekdays: Weekdays::new(form.weekdays).map_err(|e| strings::domain_error(&e))?,
        time: form.time,
        remind: form.remind,
        active: form.active,
    })
}

pub struct RoutineEditor {
    pub frame: Frame,
    editing: Option<(RoutineId, Revision)>,
    pub cue: Retained<NSTextField>,
    pub action: Retained<NSTextField>,
    minimum: Retained<NSTextField>,
    weekdays: Retained<NSSegmentedControl>,
    timed: Retained<NSButton>,
    time: Retained<NSDatePicker>,
    remind: Retained<NSButton>,
    active: Retained<NSButton>,
}

impl RoutineEditor {
    pub fn new(routine: Option<&Routine>, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let cue = field(strings::FIELD_CUE, strings::FIELD_CUE_HINT, mtm);
        let action = field(strings::FIELD_ACTION, strings::FIELD_ACTION_HINT, mtm);
        let minimum = field(strings::FIELD_MINIMUM, strings::FIELD_MINIMUM_HINT, mtm);
        let names = strings::WEEKDAYS.map(NSString::from_str);
        // SAFETY: there is no action.
        let weekdays = unsafe {
            NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
                &NSArray::from_retained_slice(&names),
                NSSegmentSwitchTracking::SelectAny,
                None,
                None,
                mtm,
            )
        };
        weekdays.setAccessibilityLabel(Some(&NSString::from_str(strings::FIELD_WEEKDAYS)));
        let timed = checkbox(strings::FIELD_TIME_CHECK, target, mtm);
        let nine = NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default();
        let content = routine.map(|routine| &routine.content);
        let shown = content.and_then(|content| content.time);
        let time = time_picker(strings::FIELD_TIME, shown.unwrap_or(nine), target, mtm);
        let remind = checkbox(strings::FIELD_REMIND_CHECK, target, mtm);
        let active = checkbox(strings::FIELD_ACTIVE_CHECK, target, mtm);

        let chosen = content.map_or(Weekdays::ALL, |content| content.weekdays);
        for (index, day) in Weekdays::WEEK.into_iter().enumerate() {
            weekdays.setSelected_forSegment(chosen.contains(day), index as isize);
        }
        let check = |button: &NSButton, on| {
            if on {
                button.setState(NSControlStateValueOn);
            }
        };
        check(&timed, shown.is_some());
        check(&remind, content.is_some_and(|content| content.remind));
        check(&active, content.is_none_or(|content| content.active));
        if let Some(content) = content {
            let set = |field: &NSTextField, text| field.setStringValue(&NSString::from_str(text));
            set(&cue, content.cue.as_str());
            set(&action, content.action.as_str());
            set(&minimum, content.minimum.as_deref().unwrap_or_default());
        }

        let horizontal = NSUserInterfaceLayoutOrientation::Horizontal;
        let days_row = stack(horizontal, &[&weekdays, &spacer(mtm)], mtm);
        let time_row = stack(horizontal, &[&timed, &time, &remind, &spacer(mtm)], mtm);
        let grid = form_grid(
            &[
                (strings::FIELD_CUE, &cue as &NSView),
                (strings::FIELD_ACTION, &action),
                (strings::FIELD_MINIMUM, &minimum),
                (strings::FIELD_WEEKDAYS, &days_row),
                (strings::FIELD_TIME, &time_row),
                (strings::FIELD_STATE, &active),
            ],
            mtm,
        );
        let note = NSString::from_str(strings::ROUTINE_NOTE);
        let note = NSTextField::wrappingLabelWithString(&note, mtm);
        note.setTextColor(Some(&NSColor::secondaryLabelColor()));
        let heading = match routine {
            Some(_) => strings::EDITOR_ROUTINE_EDIT,
            None => strings::EDITOR_ROUTINE_CREATE,
        };
        let frame = Frame::new(heading, &[&grid, &note], strings::SAVE, target, mtm);
        frame.window.setInitialFirstResponder(Some(&cue));
        let editor = Self {
            frame,
            editing: routine.map(|routine| (routine.id, routine.revision)),
            cue,
            action,
            minimum,
            weekdays,
            timed,
            time,
            remind,
            active,
        };
        editor.refresh();
        editor
    }

    /// Only a time can be reminded.
    pub fn refresh(&self) {
        let timed = self.timed.state() == NSControlStateValueOn;
        self.time.setEnabled(timed);
        self.remind.setEnabled(timed);
    }

    #[cfg(feature = "smoke")]
    pub fn set_reminder(&self, time: NaiveTime) {
        self.timed.setState(NSControlStateValueOn);
        self.time.setDateValue(&system::clock(time));
        self.remind.setState(NSControlStateValueOn);
        self.refresh();
    }

    pub fn command(&self) -> Result<Command, String> {
        let on = |button: &NSButton| button.state() == NSControlStateValueOn;
        let timed = on(&self.timed);
        let selected = |index: &usize| self.weekdays.isSelectedForSegment(*index as isize);
        let draft = parse_routine(RoutineForm {
            cue: &text_of(&self.cue),
            action: &text_of(&self.action),
            minimum: &text_of(&self.minimum),
            weekdays: (0..Weekdays::WEEK.len())
                .filter(selected)
                .map(|index| Weekdays::WEEK[index])
                .collect(),
            time: timed.then(|| system::clock_time(&self.time.dateValue())),
            // A disabled checkbox keeps its mark on screen but does not count.
            remind: timed && on(&self.remind),
            active: on(&self.active),
        })?;
        Ok(match self.editing {
            Some((id, revision)) => Command::EditRoutine(id, revision, draft),
            None => Command::CreateRoutine(draft),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_only_needs_its_text() {
        let note = parse_note(" ", " as typed\n".into(), None).unwrap();
        assert_eq!((note.title, note.body.as_str()), (None, " as typed\n"));
        assert!(parse_note("Title", " \n".into(), None).is_err());
    }

    #[test]
    fn a_routine_needs_days_and_a_time_to_remind() {
        let form = || RoutineForm {
            cue: "I sit down",
            action: "Review Today",
            minimum: " ",
            weekdays: vec![Weekday::Mon],
            time: None,
            remind: false,
            active: true,
        };
        assert_eq!(parse_routine(form()).unwrap().minimum, None);
        let mut none = form();
        none.weekdays.clear();
        assert!(parse_routine(none).is_err());
        let timeless = RoutineForm {
            remind: true,
            ..form()
        };
        let error = parse_routine(timeless).unwrap_err();
        assert_eq!(error, strings::REMINDER_NEEDS_TIME);
    }
}
