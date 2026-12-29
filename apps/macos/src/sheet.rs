//! Sheets of the main window: their common frame and the short ones.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSAccessibility, NSBackingStoreType, NSBezelStyle, NSButton, NSColor, NSControlStateValueOn,
    NSFont, NSGridCellPlacement, NSGridRowAlignment, NSGridView, NSLayoutAttribute, NSPopUpButton,
    NSTextField, NSUserInterfaceLayoutOrientation, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString, ns_string};
use ritmo_app::{Command, Today};
use ritmo_core::{Capacity, LocalDay, PlanMode, Task, TaskDraft};

use crate::editor::Editor;
use crate::strings;
use crate::window::{activate, fill, label, spacer, stack};

const WIDTH: f64 = 520.0;

/// The sheet on screen. Only one can be open.
pub enum Sheet {
    Task(Editor),
    Adjust(Adjust),
    Stuck(Stuck),
}

impl Sheet {
    pub fn frame(&self) -> &Frame {
        match self {
            Sheet::Task(sheet) => &sheet.frame,
            Sheet::Adjust(sheet) => &sheet.frame,
            Sheet::Stuck(sheet) => &sheet.frame,
        }
    }

    /// Reads the form. `Err` is a message for the user.
    pub fn command(&self) -> Result<Command, String> {
        match self {
            Sheet::Task(sheet) => sheet.command(),
            Sheet::Adjust(sheet) => sheet.command(),
            Sheet::Stuck(sheet) => sheet.command(),
        }
    }

    /// A checkbox or menu of the form changed.
    pub fn refresh(&self) {
        match self {
            Sheet::Task(sheet) => sheet.refresh(),
            Sheet::Adjust(_) => {}
            Sheet::Stuck(sheet) => sheet.refresh(),
        }
    }
}

/// Window, error message and buttons shared by all the sheets.
pub struct Frame {
    pub window: Retained<NSWindow>,
    error: Retained<NSTextField>,
    pub save: Retained<NSButton>,
}

impl Frame {
    pub fn new(
        heading: &str,
        body: &[&NSView],
        save: &str,
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let button = |title: &str, action| {
            // SAFETY: the target implements both actions with one object
            // argument and lives as long as the process.
            unsafe {
                NSButton::buttonWithTitle_target_action(
                    &NSString::from_str(title),
                    Some(target),
                    Some(action),
                    mtm,
                )
            }
        };
        let save = button(save, sel!(saveSheet:));
        save.setBezelStyle(NSBezelStyle::Push);
        save.setKeyEquivalent(ns_string!("\r"));
        let cancel = button(strings::CANCEL, sel!(cancelSheet:));
        cancel.setKeyEquivalent(ns_string!("\u{1b}"));

        let heading = label(heading, mtm);
        heading.setFont(Some(&NSFont::boldSystemFontOfSize(15.0)));
        let error = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
        error.setTextColor(Some(&NSColor::systemRedColor()));
        let buttons = stack(
            NSUserInterfaceLayoutOrientation::Horizontal,
            &[&spacer(mtm), &cancel, &save],
            mtm,
        );
        let mut views: Vec<&NSView> = vec![&heading];
        views.extend_from_slice(body);
        views.extend::<[&NSView; 2]>([&error, &buttons]);
        let content = stack(NSUserInterfaceLayoutOrientation::Vertical, &views, mtm);
        content.setAlignment(NSLayoutAttribute::Leading);
        content.setSpacing(14.0);

        // SAFETY: `setReleasedWhenClosed(false)` below keeps ownership in Rust.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WIDTH, 200.0)),
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the window is retained by `Frame`, not by AppKit.
        unsafe { window.setReleasedWhenClosed(false) };
        let root = NSView::new(mtm);
        fill(&root, &content, 20.0);
        let mut constraints = vec![root.widthAnchor().constraintEqualToConstant(WIDTH)];
        for view in &views[1..] {
            constraints.push(
                view.widthAnchor()
                    .constraintEqualToAnchor(&content.widthAnchor()),
            );
        }
        activate(&constraints);
        window.setContentView(Some(&root));
        Self {
            window,
            error,
            save,
        }
    }

    pub fn show_error(&self, message: &str) {
        self.error.setStringValue(&NSString::from_str(message));
        self.save.setEnabled(true);
    }

    pub fn show_saving(&self) {
        self.error.setStringValue(ns_string!(""));
        self.save.setEnabled(false);
    }
}

pub fn field(name: &str, hint: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let field = NSTextField::textFieldWithString(ns_string!(""), mtm);
    field.setPlaceholderString(Some(&NSString::from_str(hint)));
    field.setAccessibilityLabel(Some(&NSString::from_str(name)));
    field
}

pub fn checkbox(title: &str, target: &AnyObject, mtm: MainThreadMarker) -> Retained<NSButton> {
    // SAFETY: the target implements `refreshSheet:` with one object argument
    // and lives as long as the process.
    unsafe {
        NSButton::checkboxWithTitle_target_action(
            &NSString::from_str(title),
            Some(target),
            Some(sel!(refreshSheet:)),
            mtm,
        )
    }
}

/// Two columns: right-aligned names and their controls.
pub fn form_grid(rows: &[(&str, &NSView)], mtm: MainThreadMarker) -> Retained<NSGridView> {
    let rows: Vec<Retained<NSArray<NSView>>> = rows
        .iter()
        .map(|(name, view)| {
            let name = label(name, mtm);
            NSArray::from_slice(&[&**name as &NSView, *view])
        })
        .collect();
    let grid = NSGridView::gridViewWithViews(&NSArray::from_retained_slice(&rows), mtm);
    grid.setRowSpacing(10.0);
    grid.setColumnSpacing(8.0);
    grid.setRowAlignment(NSGridRowAlignment::FirstBaseline);
    grid.columnAtIndex(0)
        .setXPlacement(NSGridCellPlacement::Trailing);
    grid.columnAtIndex(1)
        .setXPlacement(NSGridCellPlacement::Fill);
    grid
}

fn text_of(field: &NSTextField) -> String {
    field.stringValue().to_string()
}

/// Available time and minimal day.
pub struct Adjust {
    pub frame: Frame,
    pub capacity: Retained<NSTextField>,
    minimal: Retained<NSButton>,
}

fn parse_capacity(text: &str) -> Result<Capacity, String> {
    let minutes = text
        .trim()
        .parse()
        .map_err(|_| strings::INVALID_CAPACITY.to_owned())?;
    Capacity::from_minutes(minutes).map_err(|e| strings::domain_error(&e))
}

impl Adjust {
    pub fn new(today: &Today, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let capacity = field(strings::FIELD_CAPACITY, strings::FIELD_CAPACITY_HINT, mtm);
        let minutes = today.capacity.minutes().to_string();
        capacity.setStringValue(&NSString::from_str(&minutes));
        let minimal = checkbox(strings::FIELD_MINIMAL_CHECK, target, mtm);
        if today.mode == PlanMode::Minimal {
            minimal.setState(NSControlStateValueOn);
        }
        let text =
            NSTextField::wrappingLabelWithString(&NSString::from_str(strings::ADJUST_TEXT), mtm);
        text.setTextColor(Some(&NSColor::secondaryLabelColor()));
        let grid = form_grid(
            &[
                (strings::FIELD_CAPACITY, &capacity),
                (strings::FIELD_MINIMAL, &minimal),
            ],
            mtm,
        );
        let frame = Frame::new(
            strings::ADJUST_TITLE,
            &[&text, &grid],
            strings::ADJUST_SAVE,
            target,
            mtm,
        );
        frame.window.setInitialFirstResponder(Some(&capacity));
        Self {
            frame,
            capacity,
            minimal,
        }
    }

    fn command(&self) -> Result<Command, String> {
        let mode = if self.minimal.state() == NSControlStateValueOn {
            PlanMode::Minimal
        } else {
            PlanMode::Normal
        };
        Ok(Command::PlanToday(
            parse_capacity(&text_of(&self.capacity))?,
            mode,
        ))
    }
}

/// What makes it hard to start. Never stored: it only chooses the question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Obstacle {
    DontKnowHow,
    NoTime,
    Tired,
    Missing,
    Other,
}

impl Obstacle {
    const ALL: [Obstacle; 5] = [
        Obstacle::DontKnowHow,
        Obstacle::NoTime,
        Obstacle::Tired,
        Obstacle::Missing,
        Obstacle::Other,
    ];

    fn title(self) -> &'static str {
        match self {
            Obstacle::DontKnowHow => "No sé cómo empezar",
            Obstacle::NoTime => "No tengo tiempo",
            Obstacle::Tired => "Estoy cansado o cansada",
            Obstacle::Missing => "Me falta algo",
            Obstacle::Other => "Otra cosa",
        }
    }

    fn question(self) -> &'static str {
        match self {
            Obstacle::DontKnowHow | Obstacle::Other => {
                "¿Cuál sería el primer paso? Cuanto más pequeño y concreto, mejor: «Abrir el documento»."
            }
            Obstacle::NoTime => {
                "¿Qué parte podrías hacer en unos minutos? Será el próximo paso de la tarea."
            }
            Obstacle::Tired => {
                "Puedes dejarla para mañana. No se cambia ninguna fecha límite: si vence antes, seguirás viéndola en Hoy."
            }
            Obstacle::Missing => {
                "¿Qué te falta? La tarea quedará en espera y dejará de sugerirse hasta que lo borres en Editar."
            }
        }
    }

    fn save(self) -> &'static str {
        match self {
            Obstacle::Tired => strings::POSTPONE,
            Obstacle::Missing => "Dejar en espera",
            _ => "Guardar el paso",
        }
    }

    fn needs_text(self) -> bool {
        self != Obstacle::Tired
    }

    fn command(self, task: &Task, text: &str, tomorrow: LocalDay) -> Result<Command, String> {
        if !self.needs_text() {
            return Ok(Command::PostponeTask(task.id, tomorrow));
        }
        if text.trim().is_empty() {
            return Err(strings::STUCK_NEEDS_TEXT.to_owned());
        }
        let text = Some(text.to_owned());
        let content = task.content.clone();
        let draft = if self == Obstacle::Missing {
            TaskDraft {
                waiting_for: text,
                ..content
            }
        } else {
            TaskDraft {
                next_action: text,
                ..content
            }
        };
        Ok(Command::EditTask(task.id, task.revision, draft))
    }
}

pub struct Stuck {
    pub frame: Frame,
    pub obstacles: Retained<NSPopUpButton>,
    question: Retained<NSTextField>,
    pub answer: Retained<NSTextField>,
    task: Task,
    tomorrow: LocalDay,
}

impl Stuck {
    pub fn new(task: &Task, tomorrow: LocalDay, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let obstacles = NSPopUpButton::new(mtm);
        for obstacle in Obstacle::ALL {
            obstacles.addItemWithTitle(&NSString::from_str(obstacle.title()));
        }
        obstacles.setAccessibilityLabel(Some(&NSString::from_str(strings::STUCK_REASON)));
        // SAFETY: the target implements `refreshSheet:` with one object
        // argument and lives as long as the process.
        unsafe {
            obstacles.setTarget(Some(target));
            obstacles.setAction(Some(sel!(refreshSheet:)));
        }
        let title = NSTextField::wrappingLabelWithString(
            &NSString::from_str(task.content.title.as_str()),
            mtm,
        );
        title.setMaximumNumberOfLines(3);
        let grid = form_grid(&[(strings::STUCK_REASON, &obstacles)], mtm);
        let question = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
        let answer = field(strings::STUCK, "", mtm);
        let step = task.content.next_action.as_deref().unwrap_or("");
        answer.setStringValue(&NSString::from_str(step));
        let frame = Frame::new(
            strings::STUCK,
            &[&title, &grid, &question, &answer],
            strings::SAVE,
            target,
            mtm,
        );
        frame.window.setInitialFirstResponder(Some(&answer));
        let sheet = Self {
            frame,
            obstacles,
            question,
            answer,
            task: task.clone(),
            tomorrow,
        };
        sheet.refresh();
        sheet
    }

    fn obstacle(&self) -> Obstacle {
        let index = usize::try_from(self.obstacles.indexOfSelectedItem()).unwrap_or(0);
        *Obstacle::ALL.get(index).unwrap_or(&Obstacle::Other)
    }

    fn refresh(&self) {
        let obstacle = self.obstacle();
        let question = NSString::from_str(obstacle.question());
        self.question.setStringValue(&question);
        self.answer.setAccessibilityLabel(Some(&question));
        self.answer.setHidden(!obstacle.needs_text());
        self.frame
            .save
            .setTitle(&NSString::from_str(obstacle.save()));
    }

    fn command(&self) -> Result<Command, String> {
        self.obstacle()
            .command(&self.task, &text_of(&self.answer), self.tomorrow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritmo_core::{TaskId, Title};

    #[test]
    fn zero_is_a_valid_capacity_but_blank_is_not() {
        assert_eq!(parse_capacity(" 0 ").unwrap().minutes(), 0);
        for text in ["", "mucho", "-1", "1441"] {
            assert!(parse_capacity(text).is_err(), "{text}");
        }
    }

    #[test]
    fn each_obstacle_gets_a_different_answer() {
        let mut draft = TaskDraft::titled(Title::new("Pagar").unwrap());
        draft.details = "notas".into();
        let task = Task::create(TaskId::random(), draft.clone(), chrono::Utc::now());
        let tomorrow = LocalDay {
            date: chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap(),
            timezone: chrono_tz::Europe::Madrid,
        };
        let command = |obstacle: Obstacle, text| obstacle.command(&task, text, tomorrow);

        assert_eq!(
            command(Obstacle::Tired, ""),
            Ok(Command::PostponeTask(task.id, tomorrow))
        );
        assert!(command(Obstacle::DontKnowHow, " ").is_err());
        let step = TaskDraft {
            next_action: Some("Abrir".into()),
            ..draft.clone()
        };
        assert_eq!(
            command(Obstacle::NoTime, "Abrir"),
            Ok(Command::EditTask(task.id, 1, step))
        );
        let waiting = TaskDraft {
            waiting_for: Some("el IBAN".into()),
            ..draft
        };
        assert_eq!(
            command(Obstacle::Missing, "el IBAN"),
            Ok(Command::EditTask(task.id, 1, waiting))
        );
    }
}
