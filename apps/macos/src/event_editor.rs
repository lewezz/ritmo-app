//! Sheet used to create, convert and edit appointments and time blocks.

use std::cell::Cell;

use chrono::{Duration, NaiveDate};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::sel;
use objc2_app_kit::{
    NSButton, NSColor, NSControlStateValueOn, NSDatePicker, NSDatePickerElementFlags, NSTextField,
    NSTextView, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::NSString;
use ritmo_app::Command;
use ritmo_core::{
    CalendarEvent, EventDraft, EventId, EventKind, Every, InboxItem, InboxItemId, Repeat, Revision,
    TimeSpan, Timestamp, Title,
};

use crate::editor::{date_picker, text_area};
use crate::forms::Choice;
use crate::sheet::{Frame, checkbox, field, form_grid};
use crate::window::{activate, spacer, stack};
use crate::{presenter, strings, system};

#[derive(Debug, Clone, Copy)]
enum Purpose {
    Create,
    Convert(InboxItemId),
    Edit(EventId, Revision),
}

/// Offered in the menu. Product hypothesis.
const REMIND_MINUTES: [u16; 7] = [0, 5, 10, 15, 30, 60, 1440];

pub struct EventEditor {
    pub frame: Frame,
    purpose: Purpose,
    kind: EventKind,
    /// Kept when the time does not change, so its zone does not either.
    original: Option<EventDraft>,
    pub title: Retained<NSTextField>,
    start: Retained<NSDatePicker>,
    end: Retained<NSDatePicker>,
    /// Start before the last change, to move the end along with it.
    last_start: Cell<Timestamp>,
    remind: Choice<Option<u16>>,
    repeat: RepeatField,
    details: Retained<NSTextView>,
}

/// How often, and until when. Not offered for the time reserved for a task.
struct RepeatField {
    every: Choice<Option<Every>>,
    limited: Retained<NSButton>,
    until: Retained<NSDatePicker>,
    note: Retained<NSTextField>,
    /// Dates already taken out, which the form does not show.
    skipped: Vec<NaiveDate>,
}

impl RepeatField {
    fn new(first: Timestamp, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let mut choices = vec![(strings::NO_REPEAT.to_owned(), None)];
        choices.extend(Every::ALL.map(|e| (strings::every(e).to_owned(), Some(e))));
        let every = Choice::new(strings::FIELD_REPEAT, choices, None, mtm);
        // SAFETY: the target implements `refreshSheet:` with one object
        // argument and lives as long as the process.
        unsafe {
            every.popup.setTarget(Some(target));
            every.popup.setAction(Some(sel!(refreshSheet:)));
        }
        let limited = checkbox(strings::FIELD_REPEAT_END_CHECK, target, mtm);
        let elements = NSDatePickerElementFlags::YearMonthDay;
        let until = date_picker(strings::FIELD_REPEAT_END, elements, target, mtm);
        until.setDateValue(&system::date(first + Duration::weeks(12)));
        let note = NSString::from_str(strings::REPEAT_NOTE);
        let note = NSTextField::wrappingLabelWithString(&note, mtm);
        note.setTextColor(Some(&NSColor::secondaryLabelColor()));
        let field = Self {
            every,
            limited,
            until,
            note,
            skipped: Vec::new(),
        };
        field.refresh();
        field
    }

    fn set(&mut self, repeat: &Repeat) {
        self.every.choose(Some(repeat.every));
        if let Some(until) = repeat.until {
            self.limited.setState(NSControlStateValueOn);
            self.until.setDateValue(&system::noon(until));
        }
        self.skipped = repeat.skipped.clone();
        self.refresh();
    }

    fn is_limited(&self) -> bool {
        self.limited.state() == NSControlStateValueOn
    }

    fn refresh(&self) {
        let repeats = self.every.get().flatten().is_some();
        self.limited.setEnabled(repeats);
        self.until.setEnabled(repeats && self.is_limited());
        self.note.setHidden(!repeats);
    }

    fn get(&self, first: Timestamp) -> Result<Option<Repeat>, String> {
        let Some(every) = self.every.get().flatten() else {
            return Ok(None);
        };
        let date = |at: Timestamp| at.with_timezone(&system::timezone()).date_naive();
        let until = self
            .is_limited()
            .then(|| date(system::timestamp(&self.until.dateValue())));
        if until.is_some_and(|until| until < date(first)) {
            return Err(strings::REPEAT_END_FIRST.to_owned());
        }
        Ok(Some(Repeat {
            every,
            until,
            skipped: self.skipped.clone(),
        }))
    }
}

impl EventEditor {
    pub fn create(span: TimeSpan, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let heading = strings::EDITOR_EVENT_CREATE;
        let kind = EventKind::Fixed;
        Self::build(Purpose::Create, kind, heading, None, span, target, mtm)
    }

    /// Reserves time to work on a task.
    pub fn reserve(
        task: &ritmo_core::Task,
        span: TimeSpan,
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let heading = strings::EDITOR_BLOCK_CREATE;
        let kind = EventKind::Planned(Some(task.id));
        let editor = Self::build(Purpose::Create, kind, heading, None, span, target, mtm);
        editor
            .title
            .setStringValue(&NSString::from_str(task.content.title.as_str()));
        editor
    }

    pub fn convert(
        item: &InboxItem,
        span: TimeSpan,
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let text = item.text.as_str();
        let editor = Self::build(
            Purpose::Convert(item.id),
            EventKind::Fixed,
            strings::EDITOR_EVENT_CONVERT,
            Some(text),
            span,
            target,
            mtm,
        );
        let (title, details) = presenter::conversion_proposal(text);
        editor.title.setStringValue(&NSString::from_str(&title));
        editor.details.setString(&NSString::from_str(&details));
        editor
    }

    pub fn edit(event: &CalendarEvent, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let content = &event.content;
        let heading = match content.kind {
            EventKind::Fixed => strings::EDITOR_EVENT_EDIT,
            EventKind::Planned(_) => strings::EDITOR_BLOCK_EDIT,
        };
        let purpose = Purpose::Edit(event.id, event.revision);
        let kind = content.kind;
        let mut editor = Self::build(purpose, kind, heading, None, content.span, target, mtm);
        editor
            .remind
            .select(content.remind_minutes, strings::before_start);
        editor
            .title
            .setStringValue(&NSString::from_str(content.title.as_str()));
        editor
            .details
            .setString(&NSString::from_str(&content.details));
        if let Some(repeat) = &content.repeat {
            editor.repeat.set(repeat);
        }
        editor.original = Some(content.clone());
        editor
    }

    /// Moving the start keeps the duration.
    pub fn refresh(&self) {
        let start = system::timestamp(&self.start.dateValue());
        let moved = start - self.last_start.replace(start);
        let end = system::timestamp(&self.end.dateValue());
        self.end.setDateValue(&system::date(end + moved));
        self.repeat.refresh();
    }

    #[cfg(feature = "smoke")]
    pub fn set_repeat(&self, every: Every) {
        self.repeat.every.choose(Some(every));
        self.repeat.refresh();
    }

    #[cfg(feature = "smoke")]
    pub fn set_span(&self, start: Timestamp, end: Timestamp) {
        self.start.setDateValue(&system::date(start));
        self.last_start.set(start);
        self.end.setDateValue(&system::date(end));
    }

    /// Reads the form. `Err` is a message for the user.
    pub fn command(&self) -> Result<Command, String> {
        let translate = |e| strings::domain_error(&e);
        let title = Title::new(&self.title.stringValue().to_string()).map_err(translate)?;
        let start = system::timestamp(&self.start.dateValue());
        let end = system::timestamp(&self.end.dateValue());
        let span = TimeSpan::new(start, end).map_err(translate)?;
        let unchanged = self.original.as_ref().filter(|o| o.span == span);
        let draft = EventDraft {
            title,
            span,
            timezone: unchanged.map_or_else(system::timezone, |o| o.timezone),
            kind: self.kind,
            details: self.details.string().to_string(),
            remind_minutes: self.remind.get().flatten(),
            repeat: self.repeat.get(start)?,
        };
        Ok(match self.purpose {
            Purpose::Create => Command::CreateEvent(draft),
            Purpose::Convert(id) => Command::ConvertToEvent(id, draft),
            Purpose::Edit(id, revision) => Command::EditEvent(id, revision, draft),
        })
    }

    fn build(
        purpose: Purpose,
        kind: EventKind,
        heading: &str,
        original: Option<&str>,
        span: TimeSpan,
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let title = field(strings::FIELD_EVENT, strings::FIELD_EVENT_HINT, mtm);
        let moment = |name, at| {
            let elements =
                NSDatePickerElementFlags::YearMonthDay | NSDatePickerElementFlags::HourMinute;
            let picker = date_picker(name, elements, target, mtm);
            picker.setDateValue(&system::date(at));
            picker
        };
        let start = moment(strings::FIELD_START, span.start());
        let end = moment(strings::FIELD_END, span.end());
        // Without the spacer the pickers would set the width of the column.
        let row = |picker: &NSDatePicker| {
            let horizontal = NSUserInterfaceLayoutOrientation::Horizontal;
            stack(horizontal, &[picker, &spacer(mtm)], mtm)
        };
        let (start_row, end_row) = (row(&start), row(&end));
        let (details_scroll, details) = text_area(strings::FIELD_DETAILS, mtm);
        let mut choices = vec![(strings::NO_REMINDER.to_owned(), None)];
        choices.extend(REMIND_MINUTES.map(|n| (strings::before_start(n), Some(n))));
        let remind = Choice::new(strings::FIELD_REMINDER, choices, None, mtm);
        let repeat = RepeatField::new(span.start(), target, mtm);
        let horizontal = NSUserInterfaceLayoutOrientation::Horizontal;
        let repeat_row = stack(
            horizontal,
            &[
                &repeat.every.popup,
                &repeat.limited,
                &repeat.until,
                &spacer(mtm),
            ],
            mtm,
        );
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
        rows.extend::<[(&str, &NSView); 3]>([
            (strings::FIELD_EVENT, &title),
            (strings::FIELD_START, &start_row),
            (strings::FIELD_END, &end_row),
        ]);
        if kind == EventKind::Fixed {
            rows.push((strings::FIELD_REPEAT, &repeat_row));
        }
        rows.extend::<[(&str, &NSView); 2]>([
            (strings::FIELD_REMINDER, &remind.popup),
            (strings::FIELD_DETAILS, &details_scroll),
        ]);
        let grid = form_grid(&rows, mtm);
        activate(&[details_scroll
            .heightAnchor()
            .constraintEqualToConstant(80.0)]);
        let frame = Frame::new(heading, &[&grid, &repeat.note], strings::SAVE, target, mtm);
        frame.window.setInitialFirstResponder(Some(&title));
        Self {
            frame,
            purpose,
            kind,
            original: None,
            title,
            // As the picker reads it back, without seconds.
            last_start: Cell::new(system::timestamp(&start.dateValue())),
            start,
            end,
            remind,
            repeat,
            details,
        }
    }
}
