//! Sheet used to create, convert and edit tasks.

use std::cell::Cell;

use chrono::NaiveDate;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAccessibility, NSBorderType, NSButton, NSColor, NSControlStateValueOn, NSDatePicker,
    NSDatePickerElementFlags, NSDatePickerStyle, NSFont, NSScrollView, NSStackView, NSTextField,
    NSTextView, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSDate, NSString};
use ritmo_app::Command;
use ritmo_core::{
    Estimate, InboxItem, InboxItemId, LocalDay, Revision, Task, TaskDraft, TaskId, Title,
};

use crate::sheet::{Frame, checkbox, field, form_grid};
use crate::window::{activate, spacer, stack};
use crate::{presenter, strings, system};

#[derive(Debug, Clone, Copy)]
enum Purpose {
    Create,
    Convert(InboxItemId),
    Edit(TaskId, Revision),
}

/// Checkbox plus date picker for an optional calendar date.
struct DayField {
    check: Retained<NSButton>,
    picker: Retained<NSDatePicker>,
    row: Retained<NSStackView>,
    /// Kept when the date does not change, so its time zone does not either.
    original: Cell<Option<LocalDay>>,
}

impl DayField {
    fn new(name: &str, check: &str, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let check = checkbox(check, target, mtm);
        let picker = NSDatePicker::new(mtm);
        picker.setDatePickerStyle(NSDatePickerStyle::TextFieldAndStepper);
        picker.setDatePickerElements(NSDatePickerElementFlags::YearMonthDay);
        picker.setDateValue(&NSDate::now());
        picker.setEnabled(false);
        picker.setAccessibilityLabel(Some(&NSString::from_str(name)));
        let row = stack(
            NSUserInterfaceLayoutOrientation::Horizontal,
            &[&check, &picker, &spacer(mtm)],
            mtm,
        );
        Self {
            check,
            picker,
            row,
            original: Cell::new(None),
        }
    }

    fn is_on(&self) -> bool {
        self.check.state() == NSControlStateValueOn
    }

    fn set(&self, day: Option<LocalDay>) {
        self.original.set(day);
        if let Some(day) = day {
            self.check.setState(NSControlStateValueOn);
            self.picker.setDateValue(&system::noon(day.date));
        }
        self.picker.setEnabled(self.is_on());
    }

    fn get(&self) -> Option<LocalDay> {
        self.is_on()
            .then(|| system::local_date(&self.picker.dateValue()))
            .flatten()
            .map(|date| choose_day(date, self.original.get()))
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
    details: Retained<NSTextView>,
}

/// Raw contents of the form.
struct Form<'a> {
    title: &'a str,
    next: &'a str,
    minutes: &'a str,
    due: Option<LocalDay>,
    important: bool,
    not_before: Option<LocalDay>,
    waiting: &'a str,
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
    })
}

fn choose_day(date: NaiveDate, original: Option<LocalDay>) -> LocalDay {
    match original {
        Some(due) if due.date == date => due,
        _ => LocalDay {
            date,
            timezone: system::timezone(),
        },
    }
}

impl Editor {
    pub fn create(target: &AnyObject, mtm: MainThreadMarker) -> Self {
        Self::build(Purpose::Create, strings::EDITOR_CREATE, None, target, mtm)
    }

    pub fn convert(item: &InboxItem, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let text = item.text.as_str();
        let editor = Self::build(
            Purpose::Convert(item.id),
            strings::EDITOR_CONVERT,
            Some(text),
            target,
            mtm,
        );
        let (title, details) = presenter::conversion_proposal(text);
        editor.title.setStringValue(&NSString::from_str(&title));
        editor.details.setString(&NSString::from_str(&details));
        editor
    }

    pub fn edit(task: &Task, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let editor = Self::build(
            Purpose::Edit(task.id, task.revision),
            strings::EDITOR_EDIT,
            None,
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
        editor.not_before.set(content.not_before);
        if content.important {
            editor.important.setState(NSControlStateValueOn);
        }
        set(
            &editor.waiting,
            content.waiting_for.as_deref().unwrap_or(""),
        );
        editor
    }

    /// Enables the pickers whose checkbox is on.
    pub fn refresh(&self) {
        for field in [&self.due, &self.not_before] {
            field.picker.setEnabled(field.is_on());
        }
    }

    #[cfg(feature = "smoke")]
    pub fn set_due(&self, date: NaiveDate) {
        self.due.set(Some(choose_day(date, None)));
    }

    /// Reads the form. `Err` is a message for the user.
    pub fn command(&self) -> Result<Command, String> {
        let draft = parse(Form {
            title: &self.title.stringValue().to_string(),
            next: &self.next.stringValue().to_string(),
            minutes: &self.minutes.stringValue().to_string(),
            due: self.due.get(),
            important: self.important.state() == NSControlStateValueOn,
            not_before: self.not_before.get(),
            waiting: &self.waiting.stringValue().to_string(),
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
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let title = field(strings::FIELD_TITLE, strings::FIELD_TITLE_HINT, mtm);
        let next = field(strings::FIELD_NEXT, strings::FIELD_NEXT_HINT, mtm);
        let minutes = field(strings::FIELD_MINUTES, strings::FIELD_MINUTES_HINT, mtm);
        let waiting = field(strings::FIELD_WAITING, strings::FIELD_WAITING_HINT, mtm);
        let due = DayField::new(strings::FIELD_DUE, strings::FIELD_DUE_CHECK, target, mtm);
        let not_before = DayField::new(
            strings::FIELD_NOT_BEFORE,
            strings::FIELD_NOT_BEFORE_CHECK,
            target,
            mtm,
        );
        let important = checkbox(strings::FIELD_IMPORTANT_CHECK, target, mtm);
        let (details_scroll, details) = text_area(mtm);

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
        rows.extend::<[(&str, &NSView); 8]>([
            (strings::FIELD_TITLE, &title),
            (strings::FIELD_NEXT, &next),
            (strings::FIELD_MINUTES, &minutes),
            (strings::FIELD_DUE, &due.row),
            (strings::FIELD_IMPORTANT, &important),
            (strings::FIELD_NOT_BEFORE, &not_before.row),
            (strings::FIELD_WAITING, &waiting),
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
            details,
        }
    }
}

/// Plain text editor. Tab moves to the next field, as in the rest of the form.
fn text_area(mtm: MainThreadMarker) -> (Retained<NSScrollView>, Retained<NSTextView>) {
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
    text.setAccessibilityLabel(Some(&NSString::from_str(strings::FIELD_DETAILS)));
    (scroll, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form<'a>(title: &'a str, minutes: &'a str) -> Form<'a> {
        Form {
            title,
            next: "",
            minutes,
            due: None,
            important: false,
            not_before: None,
            waiting: "",
            details: "",
        }
    }

    #[test]
    fn only_the_title_is_required() {
        let draft = parse(form(" Pagar ", " ")).unwrap();
        assert_eq!(draft.title.as_str(), "Pagar");
        assert_eq!(draft.estimate, None);
        assert!(parse(form(" ", "")).is_err());
    }

    #[test]
    fn invalid_minutes_are_reported_instead_of_ignored() {
        for text in ["diez", "0", "-5", "1441", "10,5"] {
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
        let tokyo = LocalDay {
            date,
            timezone: chrono_tz::Asia::Tokyo,
        };
        assert_eq!(choose_day(date, Some(tokyo)), tokyo);
        assert_eq!(
            choose_day(date.succ_opt().unwrap(), Some(tokyo)).timezone,
            system::timezone()
        );
    }

    #[test]
    fn dates_survive_the_round_trip_through_the_picker() {
        for (y, m, d) in [(2026, 12, 31), (2027, 3, 28), (2027, 10, 31)] {
            let date = NaiveDate::from_ymd_opt(y, m, d).unwrap();
            assert_eq!(system::local_date(&system::noon(date)), Some(date));
        }
    }
}
