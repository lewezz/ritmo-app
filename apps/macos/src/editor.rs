//! Sheet used to create, convert and edit tasks.

use std::cell::Cell;

use chrono::{Duration, NaiveDate, NaiveTime, Utc};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::sel;
use objc2_app_kit::{
    NSAccessibility, NSBorderType, NSButton, NSColor, NSControlStateValueOn, NSDatePicker,
    NSDatePickerElementFlags, NSDatePickerStyle, NSFont, NSScrollView, NSStackView, NSTextField,
    NSTextView, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSDate, NSString};
use ritmo_app::Command;
use ritmo_core::{
    Due, Estimate, InboxItem, InboxItemId, LocalDay, Project, ProjectId, Revision, Task, TaskDraft,
    TaskId, Timestamp, Title, local_instant,
};

use crate::forms::{Choice, project_choice};
use crate::sheet::{Frame, checkbox, field, form_grid};
use crate::window::{activate, spacer, stack};
use crate::{presenter, strings, system};

#[derive(Debug, Clone, Copy)]
enum Purpose {
    Create,
    Convert(InboxItemId),
    Edit(TaskId, Revision),
}

/// Checkbox plus date and time of the reminder of a task.
struct MomentField {
    check: Retained<NSButton>,
    picker: Retained<NSDatePicker>,
    row: Retained<NSStackView>,
    original: Cell<Option<Timestamp>>,
}

impl MomentField {
    fn new(target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let check = checkbox(strings::FIELD_REMINDER_CHECK, target, mtm);
        let elements =
            NSDatePickerElementFlags::YearMonthDay | NSDatePickerElementFlags::HourMinute;
        let picker = date_picker(strings::FIELD_REMINDER, elements, target, mtm);
        // Tomorrow morning, until the user says otherwise.
        let zone = system::timezone();
        let tomorrow = Utc::now().with_timezone(&zone).date_naive() + Duration::days(1);
        let nine = NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default();
        picker.setDateValue(&system::date(local_instant(tomorrow, nine, zone)));
        let horizontal = NSUserInterfaceLayoutOrientation::Horizontal;
        let row = stack(horizontal, &[&check, &picker, &spacer(mtm)], mtm);
        let field = Self {
            check,
            picker,
            row,
            original: Cell::new(None),
        };
        field.refresh();
        field
    }

    fn refresh(&self) {
        self.picker
            .setEnabled(self.check.state() == NSControlStateValueOn);
    }

    fn set(&self, at: Option<Timestamp>) {
        self.original.set(at);
        if let Some(at) = at {
            self.check.setState(NSControlStateValueOn);
            self.picker.setDateValue(&system::date(at));
        }
        self.refresh();
    }

    fn get(&self, now: Timestamp) -> Result<Option<Timestamp>, String> {
        if self.check.state() != NSControlStateValueOn {
            return Ok(None);
        }
        let at = system::timestamp(&self.picker.dateValue());
        choose_reminder(at, self.original.get(), now)
    }
}

/// An old reminder that already happened can stay; a new one must be to come.
fn choose_reminder(
    at: Timestamp,
    original: Option<Timestamp>,
    now: Timestamp,
) -> Result<Option<Timestamp>, String> {
    let minute = |at: Timestamp| at.timestamp().div_euclid(60);
    match original {
        Some(original) if minute(original) == minute(at) => Ok(Some(original)),
        _ if at <= now => Err(strings::REMINDER_PAST.to_owned()),
        _ => Ok(Some(at)),
    }
}

pub fn date_picker(
    name: &str,
    elements: NSDatePickerElementFlags,
    target: &AnyObject,
    mtm: MainThreadMarker,
) -> Retained<NSDatePicker> {
    let picker = NSDatePicker::new(mtm);
    picker.setDatePickerStyle(NSDatePickerStyle::TextFieldAndStepper);
    picker.setDatePickerElements(elements);
    picker.setAccessibilityLabel(Some(&NSString::from_str(name)));
    // SAFETY: the target implements `refreshSheet:` with one object argument
    // and lives as long as the process.
    unsafe {
        picker.setTarget(Some(target));
        picker.setAction(Some(sel!(refreshSheet:)));
    }
    picker
}

pub fn time_picker(
    name: &str,
    time: NaiveTime,
    target: &AnyObject,
    mtm: MainThreadMarker,
) -> Retained<NSDatePicker> {
    let picker = date_picker(name, NSDatePickerElementFlags::HourMinute, target, mtm);
    picker.setDateValue(&system::clock(time));
    picker
}

/// Checkbox plus date picker for an optional calendar date.
struct DayField {
    check: Retained<NSButton>,
    picker: Retained<NSDatePicker>,
    /// Checkbox and picker of an optional time of that date.
    time: Option<(Retained<NSButton>, Retained<NSDatePicker>)>,
    row: Retained<NSStackView>,
    /// Kept when it does not change, so its time zone does not either.
    original: Cell<Option<Due>>,
}

impl DayField {
    fn new(
        name: &str,
        check: &str,
        with_time: bool,
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let check = checkbox(check, target, mtm);
        let picker = date_picker(name, NSDatePickerElementFlags::YearMonthDay, target, mtm);
        picker.setDateValue(&NSDate::now());
        let time = with_time.then(|| {
            let end_of_work = NaiveTime::from_hms_opt(17, 0, 0).unwrap_or_default();
            let check = checkbox(strings::FIELD_DUE_TIME_CHECK, target, mtm);
            let picker = time_picker(strings::FIELD_DUE_TIME, end_of_work, target, mtm);
            (check, picker)
        });
        let space = spacer(mtm);
        let mut views: Vec<&NSView> = vec![&check, &picker];
        if let Some((check, picker)) = &time {
            views.extend::<[&NSView; 2]>([check, picker]);
        }
        views.push(&space);
        let row = stack(NSUserInterfaceLayoutOrientation::Horizontal, &views, mtm);
        let field = Self {
            check,
            picker,
            time,
            row,
            original: Cell::new(None),
        };
        field.refresh();
        field
    }

    fn is_on(&self) -> bool {
        self.check.state() == NSControlStateValueOn
    }

    /// Enables what the checkboxes allow.
    fn refresh(&self) {
        let on = self.is_on();
        self.picker.setEnabled(on);
        if let Some((check, picker)) = &self.time {
            check.setEnabled(on);
            picker.setEnabled(on && check.state() == NSControlStateValueOn);
        }
    }

    fn set(&self, due: Option<Due>) {
        self.original.set(due);
        if let Some(due) = due {
            self.check.setState(NSControlStateValueOn);
            self.picker.setDateValue(&system::noon(due.day.date));
            if let (Some((check, picker)), Some(time)) = (&self.time, due.time) {
                check.setState(NSControlStateValueOn);
                picker.setDateValue(&system::clock(time));
            }
        }
        self.refresh();
    }

    fn get(&self) -> Option<Due> {
        if !self.is_on() {
            return None;
        }
        let date = system::local_date(&self.picker.dateValue())?;
        let time = self.time.as_ref().and_then(|(check, picker)| {
            (check.state() == NSControlStateValueOn)
                .then(|| system::clock_time(&picker.dateValue()))
        });
        Some(choose_due(date, time, self.original.get()))
    }
}

pub struct Editor {
    pub frame: Frame,
    purpose: Purpose,
    pub title: Retained<NSTextField>,
    next: Retained<NSTextField>,
    pub minutes: Retained<NSTextField>,
    due: DayField,
    important: Retained<NSButton>,
    not_before: DayField,
    waiting: Retained<NSTextField>,
    project: Choice<Option<ProjectId>>,
    remind: MomentField,
    details: Retained<NSTextView>,
}

/// Raw contents of the form.
struct Form<'a> {
    title: &'a str,
    next: &'a str,
    minutes: &'a str,
    due: Option<Due>,
    important: bool,
    not_before: Option<LocalDay>,
    waiting: &'a str,
    project: Option<ProjectId>,
    remind_at: Option<Timestamp>,
    details: &'a str,
}

fn parse_estimate(text: &str) -> Result<Option<Estimate>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let minutes = text
        .parse()
        .map_err(|_| strings::INVALID_MINUTES.to_owned())?;
    Estimate::from_minutes(minutes)
        .map(Some)
        .map_err(|e| strings::domain_error(&e))
}

fn parse(form: Form<'_>) -> Result<TaskDraft, String> {
    Ok(TaskDraft {
        title: Title::new(form.title).map_err(|e| strings::domain_error(&e))?,
        next_action: Some(form.next.to_owned()),
        details: form.details.to_owned(),
        estimate: parse_estimate(form.minutes)?,
        due: form.due,
        important: form.important,
        not_before: form.not_before,
        waiting_for: Some(form.waiting.to_owned()),
        project: form.project,
        remind_at: form.remind_at,
    })
}

fn choose_due(date: NaiveDate, time: Option<NaiveTime>, original: Option<Due>) -> Due {
    match original {
        Some(due) if due.day.date == date && due.time == time => due,
        _ => Due {
            day: LocalDay {
                date,
                timezone: system::timezone(),
            },
            time,
        },
    }
}

impl Editor {
    /// `project` is the one proposed for the task.
    pub fn create(
        project: Option<ProjectId>,
        projects: &[Project],
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let choice = project_choice(projects, project, mtm);
        let heading = strings::EDITOR_CREATE;
        Self::build(Purpose::Create, heading, None, choice, target, mtm)
    }

    pub fn convert(
        item: &InboxItem,
        projects: &[Project],
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let text = item.text.as_str();
        let editor = Self::build(
            Purpose::Convert(item.id),
            strings::EDITOR_CONVERT,
            Some(text),
            project_choice(projects, None, mtm),
            target,
            mtm,
        );
        let (title, details) = presenter::conversion_proposal(text);
        editor.title.setStringValue(&NSString::from_str(&title));
        editor.details.setString(&NSString::from_str(&details));
        editor
    }

    pub fn edit(
        task: &Task,
        projects: &[Project],
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let editor = Self::build(
            Purpose::Edit(task.id, task.revision),
            strings::EDITOR_EDIT,
            None,
            project_choice(projects, task.content.project, mtm),
            target,
            mtm,
        );
        let content = &task.content;
        let set = |field: &NSTextField, text: &str| field.setStringValue(&NSString::from_str(text));
        set(&editor.title, content.title.as_str());
        set(&editor.next, content.next_action.as_deref().unwrap_or(""));
        if let Some(estimate) = content.estimate {
            set(&editor.minutes, &estimate.minutes().to_string());
        }
        editor
            .details
            .setString(&NSString::from_str(&content.details));
        editor.due.set(content.due);
        editor.not_before.set(content.not_before.map(Due::from));
        editor.remind.set(content.remind_at);
        if content.important {
            editor.important.setState(NSControlStateValueOn);
        }
        set(
            &editor.waiting,
            content.waiting_for.as_deref().unwrap_or(""),
        );
        editor
    }

    pub fn refresh(&self) {
        self.due.refresh();
        self.not_before.refresh();
        self.remind.refresh();
    }

    #[cfg(feature = "smoke")]
    pub fn set_due(&self, date: NaiveDate) {
        let time = NaiveTime::from_hms_opt(18, 30, 0);
        self.due.set(Some(choose_due(date, time, None)));
    }

    /// Reads the form. `Err` is a message for the user.
    pub fn command(&self) -> Result<Command, String> {
        let draft = parse(Form {
            title: &self.title.stringValue().to_string(),
            next: &self.next.stringValue().to_string(),
            minutes: &self.minutes.stringValue().to_string(),
            due: self.due.get(),
            important: self.important.state() == NSControlStateValueOn,
            not_before: self.not_before.get().map(|due| due.day),
            waiting: &self.waiting.stringValue().to_string(),
            project: self.project.get().flatten(),
            remind_at: self.remind.get(Utc::now())?,
            details: &self.details.string().to_string(),
        })?;
        Ok(match self.purpose {
            Purpose::Create => Command::CreateTask(draft),
            Purpose::Convert(id) => Command::Convert(id, draft),
            Purpose::Edit(id, revision) => Command::EditTask(id, revision, draft),
        })
    }

    fn build(
        purpose: Purpose,
        heading: &str,
        original: Option<&str>,
        project: Choice<Option<ProjectId>>,
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let title = field(strings::FIELD_TITLE, strings::FIELD_TITLE_HINT, mtm);
        let next = field(strings::FIELD_NEXT, strings::FIELD_NEXT_HINT, mtm);
        let minutes = field(strings::FIELD_MINUTES, strings::FIELD_MINUTES_HINT, mtm);
        let waiting = field(strings::FIELD_WAITING, strings::FIELD_WAITING_HINT, mtm);
        let due = DayField::new(
            strings::FIELD_DUE,
            strings::FIELD_DUE_CHECK,
            true,
            target,
            mtm,
        );
        let not_before = DayField::new(
            strings::FIELD_NOT_BEFORE,
            strings::FIELD_NOT_BEFORE_CHECK,
            false,
            target,
            mtm,
        );
        let remind = MomentField::new(target, mtm);
        let important = checkbox(strings::FIELD_IMPORTANT_CHECK, target, mtm);
        let (details_scroll, details) = text_area(strings::FIELD_DETAILS, mtm);

        let original = original.map(|text| {
            let label = NSTextField::wrappingLabelWithString(&NSString::from_str(text), mtm);
            label.setMaximumNumberOfLines(4);
            label.setTextColor(Some(&NSColor::secondaryLabelColor()));
            label
        });
        let mut rows: Vec<(&str, &NSView)> = Vec::new();
        if let Some(original) = &original {
            rows.push((strings::FIELD_ORIGINAL, original));
        }
        rows.extend::<[(&str, &NSView); 10]>([
            (strings::FIELD_TITLE, &title),
            (strings::FIELD_NEXT, &next),
            (strings::FIELD_MINUTES, &minutes),
            (strings::FIELD_DUE, &due.row),
            (strings::FIELD_IMPORTANT, &important),
            (strings::FIELD_NOT_BEFORE, &not_before.row),
            (strings::FIELD_REMINDER, &remind.row),
            (strings::FIELD_WAITING, &waiting),
            (strings::FIELD_PROJECT, &project.popup),
            (strings::FIELD_DETAILS, &details_scroll),
        ]);
        let grid = form_grid(&rows, mtm);
        activate(&[details_scroll
            .heightAnchor()
            .constraintEqualToConstant(80.0)]);
        let frame = Frame::new(heading, &[&grid], strings::SAVE, target, mtm);
        frame.window.setInitialFirstResponder(Some(&title));

        Self {
            frame,
            purpose,
            title,
            next,
            minutes,
            due,
            important,
            not_before,
            waiting,
            project,
            remind,
            details,
        }
    }
}

/// Plain text editor. Tab moves to the next field, as in the rest of the form.
pub fn text_area(
    name: &str,
    mtm: MainThreadMarker,
) -> (Retained<NSScrollView>, Retained<NSTextView>) {
    let scroll = NSTextView::scrollableTextView(mtm);
    let text = scroll
        .documentView()
        .and_then(|view| view.downcast::<NSTextView>().ok())
        .unwrap_or_else(|| {
            let text = NSTextView::new(mtm);
            scroll.setDocumentView(Some(&text));
            text
        });
    scroll.setBorderType(NSBorderType::BezelBorder);
    text.setRichText(false);
    text.setAllowsUndo(true);
    text.setFieldEditor(false);
    text.setFont(Some(&NSFont::systemFontOfSize(NSFont::systemFontSize())));
    text.setAccessibilityLabel(Some(&NSString::from_str(name)));
    (scroll, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_reminder_must_be_to_come() {
        let now: Timestamp = "2026-12-28T09:00:30Z".parse().unwrap();
        let ago = now - Duration::hours(1);
        assert!(choose_reminder(ago, None, now).is_err());
        assert_eq!(choose_reminder(ago, Some(ago), now), Ok(Some(ago)));
        let later = now + Duration::hours(1);
        assert_eq!(choose_reminder(later, Some(ago), now), Ok(Some(later)));
    }

    fn form<'a>(title: &'a str, minutes: &'a str) -> Form<'a> {
        Form {
            title,
            next: "",
            minutes,
            due: None,
            important: false,
            not_before: None,
            waiting: "",
            project: None,
            remind_at: None,
            details: "",
        }
    }

    #[test]
    fn only_the_title_is_required() {
        let draft = parse(form(" Pay ", " ")).unwrap();
        assert_eq!(draft.title.as_str(), "Pay");
        assert_eq!(draft.estimate, None);
        assert!(parse(form(" ", "")).is_err());
    }

    #[test]
    fn invalid_minutes_are_reported_instead_of_ignored() {
        for text in ["ten", "0", "-5", "1441", "10,5"] {
            assert!(parse(form("a", text)).is_err(), "{text}");
        }
        assert_eq!(
            parse(form("a", " 10 ")).unwrap().estimate,
            Some(Estimate::from_minutes(10).unwrap())
        );
    }

    #[test]
    fn an_unchanged_date_keeps_its_time_zone() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let time = NaiveTime::from_hms_opt(9, 0, 0);
        let tokyo = Due {
            day: LocalDay {
                date,
                timezone: chrono_tz::Asia::Tokyo,
            },
            time,
        };
        let zone = |date, time| choose_due(date, time, Some(tokyo)).day.timezone;
        assert_eq!(choose_due(date, time, Some(tokyo)), tokyo);
        assert_eq!(zone(date.succ_opt().unwrap(), time), system::timezone());
        assert_eq!(zone(date, None), system::timezone());
    }

    #[test]
    fn dates_survive_the_round_trip_through_the_picker() {
        for (y, m, d) in [(2026, 12, 31), (2027, 3, 28), (2027, 10, 31)] {
            let date = NaiveDate::from_ymd_opt(y, m, d).unwrap();
            assert_eq!(system::local_date(&system::noon(date)), Some(date));
        }
        for (h, m) in [(0, 0), (2, 30), (23, 59)] {
            let time = NaiveTime::from_hms_opt(h, m, 0).unwrap();
            assert_eq!(system::clock_time(&system::clock(time)), time);
        }
    }
}
