//! Smoke test of the real window, compiled only with the `smoke` feature.
//!
//! It runs inside the process and uses real key events, menus and controls
//! against a temporary profile. It does not replace a manual check of
//! VoiceOver, focus rings or the look of the window on screen.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use dispatch2::{DispatchQueue, DispatchTime};
use objc2::runtime::AnyObject;
use objc2::{msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
    NSBitmapImageFileType, NSEvent, NSEventModifierFlags, NSEventType, NSText, NSView, NSWindow,
};
use objc2_foundation::{NSDictionary, NSIndexSet, NSPoint, NSString};
use ritmo_core::{InboxState, TaskState};

use crate::controller::{Controller, with_controller};
use crate::presenter::CardButton;
use crate::sheet::Sheet;
use crate::strings;

const TEXT: &str = "Pagar factura de Íñigo — ¿20 €?";
const DRAFT: &str = "a medio escribir ñ";
const STEP_TIMEOUT: Duration = Duration::from_secs(5);

/// Returns true once the step is satisfied. Steps that only act return true at once.
type Step = (&'static str, Box<dyn Fn(&Controller) -> bool>);

struct Run {
    steps: Vec<Step>,
    next: usize,
    since: Instant,
}

fn step(name: &'static str, work: impl Fn(&Controller) -> bool + 'static) -> Step {
    (name, Box::new(work))
}

pub fn start(phase: &str, output: PathBuf) {
    let steps = match phase {
        "write" => write_steps(output),
        "read" => read_steps(output),
        "fail" => fail_steps(output),
        other => {
            eprintln!("SMOKE unknown phase {other}");
            std::process::exit(2);
        }
    };
    schedule(Run {
        steps,
        next: 0,
        since: Instant::now(),
    });
}

thread_local! {
    static RUN: std::cell::RefCell<Option<Run>> = const { std::cell::RefCell::new(None) };
}

fn schedule(run: Run) {
    RUN.with(|cell| cell.replace(Some(run)));
    let when = DispatchTime::try_from(Duration::from_millis(30)).unwrap_or(DispatchTime::NOW);
    let _ = DispatchQueue::main().after(when, tick);
}

fn tick() {
    let Some(mut run) = RUN.with(|cell| cell.take()) else {
        return;
    };
    let Some((name, work)) = run.steps.get(run.next) else {
        println!("SMOKE OK {} steps", run.steps.len());
        // From the event loop, like the menu does: while a main queue block is
        // running the queue is blocked, and quitting waits for a reply sent to it.
        with_controller(|c| {
            let app = NSApplication::sharedApplication(objc2::MainThreadOnly::mtm(c));
            // SAFETY: `terminate:` takes one nullable object argument.
            let () = unsafe {
                msg_send![
                    &*app,
                    performSelector: sel!(terminate:),
                    withObject: None::<&AnyObject>,
                    afterDelay: 0.0f64
                ]
            };
        });
        return;
    };
    if with_controller(|controller| work(controller)) == Some(true) {
        println!("ok   {name}");
        run.next += 1;
        run.since = Instant::now();
    } else if run.since.elapsed() > STEP_TIMEOUT {
        let status = with_controller(status).unwrap_or_default();
        println!("FAIL {name} (status: {status:?})");
        std::process::exit(1);
    }
    schedule(run);
}

// MARK: helpers

fn status(c: &Controller) -> String {
    c.ui()
        .map(|ui| ui.status.stringValue().to_string())
        .unwrap_or_default()
}

fn field(c: &Controller) -> String {
    c.ui()
        .map(|ui| ui.capture.stringValue().to_string())
        .unwrap_or_default()
}

fn key(
    window: &NSWindow,
    text: &str,
    flags: NSEventModifierFlags,
) -> Option<objc2::rc::Retained<NSEvent>> {
    let code = match text {
        "\r" => 36,
        "\u{1b}" => 53,
        _ => 0,
    };
    let text = NSString::from_str(text);
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        NSEventType::KeyDown, NSPoint::new(0.0, 0.0), flags, 0.0, window.windowNumber(), None,
        &text, &text, false, code,
    )
}

/// Types on whatever has the focus of the window.
fn type_text(window: &NSWindow, text: &str) {
    for c in text.chars() {
        if let Some(event) = key(window, &c.to_string(), NSEventModifierFlags::empty()) {
            window.sendEvent(&event);
        }
    }
}

/// Presses a menu shortcut. False if no enabled item took it.
fn shortcut(c: &Controller, text: &str) -> bool {
    let app = NSApplication::sharedApplication(objc2::MainThreadOnly::mtm(c));
    let (Some(ui), Some(menu)) = (c.ui(), app.mainMenu()) else {
        return false;
    };
    key(&ui.window, text, NSEventModifierFlags::Command)
        .is_some_and(|event| menu.performKeyEquivalent(&event))
}

fn select_first(c: &Controller) -> bool {
    let Some(ui) = c.ui() else { return false };
    ui.window.makeFirstResponder(Some(&ui.list));
    ui.list
        .selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(0), false);
    ui.list.selectedRow() == 0
}

fn has_plan(c: &Controller) -> bool {
    c.snapshot().is_some_and(|s| s.today.plan.is_some())
}

/// Label and title of the card, as shown.
fn card_text(c: &Controller) -> (String, String) {
    c.ui()
        .filter(|ui| !ui.card.view.isHidden())
        .map(|ui| {
            (
                ui.card.label.stringValue().to_string(),
                ui.card.title.stringValue().to_string(),
            )
        })
        .unwrap_or_default()
}

fn press_card(c: &Controller, wanted: impl Fn(CardButton) -> bool) -> bool {
    let (Some(ui), Some(screen)) = (c.ui(), c.screen()) else {
        return false;
    };
    let buttons = screen.card.as_ref().map(|card| card.buttons.clone());
    let position = buttons.and_then(|b| b.into_iter().position(wanted));
    let Some(button) = position.and_then(|p| ui.card.buttons.get(p)) else {
        return false;
    };
    // SAFETY: a nil sender is valid for performClick.
    unsafe { button.performClick(None) };
    true
}

fn row_titles(c: &Controller) -> Vec<String> {
    let rows = c.screen().map(|s| s.rows.clone()).unwrap_or_default();
    rows.into_iter().map(|row| row.title).collect()
}

fn task_is(c: &Controller, check: impl Fn(TaskState) -> bool) -> bool {
    c.snapshot()
        .is_some_and(|s| s.tasks.len() == 1 && check(s.tasks[0].state))
}

fn picture(view: Option<objc2::rc::Retained<NSView>>, path: &Path) -> bool {
    let Some(view) = view else { return false };
    view.layoutSubtreeIfNeeded();
    let Some(bitmap) = view.bitmapImageRepForCachingDisplayInRect(view.bounds()) else {
        return false;
    };
    view.cacheDisplayInRect_toBitmapImageRep(view.bounds(), &bitmap);
    // SAFETY: an empty dictionary is valid for every file type.
    let data = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    };
    data.is_some_and(|data| std::fs::write(path, data.to_vec()).is_ok())
}

fn shoot(output: &Path, name: &'static str) -> Step {
    let path = output.join(format!("{name}.png"));
    step(name, move |c| {
        let window = match (c.sheet(), c.ui()) {
            (Some(sheet), _) => sheet.frame().window.clone(),
            (None, Some(ui)) => ui.window.clone(),
            _ => return false,
        };
        // The frame view draws the background and the title bar too.
        // SAFETY: the superview is retained by the window during the call.
        let frame = window.contentView().and_then(|v| unsafe { v.superview() });
        picture(frame, &path)
    })
}

fn appearance(dark: bool) -> Step {
    let name = if dark { "dark mode" } else { "light mode" };
    step(name, move |c| {
        // SAFETY: reading immutable AppKit constants.
        let name = unsafe {
            if dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        let appearance = NSAppearance::appearanceNamed(name);
        NSApplication::sharedApplication(objc2::MainThreadOnly::mtm(c))
            .setAppearance(appearance.as_deref());
        appearance.is_some()
    })
}

// MARK: phases

fn opened() -> Step {
    step("storage opens", |c| c.snapshot().is_some())
}

fn write_steps(output: PathBuf) -> Vec<Step> {
    vec![
        opened(),
        appearance(false),
        step("first launch: empty Today, focus on capture", |c| {
            let Some(ui) = c.ui() else { return false };
            let editing = ui.capture.currentEditor().is_some();
            editing
                && !ui.empty.isHidden()
                && ui.heading.stringValue().to_string() == strings::TODAY
        }),
        shoot(&output, "1-today-empty"),
        step("type and press Return", |c| {
            let Some(ui) = c.ui() else { return false };
            type_text(&ui.window, TEXT);
            let typed = field(c) == TEXT;
            type_text(&ui.window, "\r");
            typed
        }),
        step("capture is confirmed and the field is ready again", |c| {
            field(c).is_empty()
                && status(c) == strings::CAPTURED
                && c.ui()
                    .is_some_and(|ui| ui.capture.currentEditor().is_some())
        }),
        step("⌘2 opens the inbox", |c| shortcut(c, "2")),
        step("the text is listed verbatim", |c| row_titles(c) == [TEXT]),
        shoot(&output, "2-inbox"),
        step("⌘T converts the selected entry", |c| {
            select_first(c) && shortcut(c, "t") && c.sheet().is_some()
        }),
        step("an invalid duration is rejected", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Task(e) = &*sheet else {
                return false;
            };
            e.frame.window.makeFirstResponder(Some(&e.minutes));
            type_text(&e.frame.window, "diez");
            // SAFETY: a nil sender is valid for performClick.
            unsafe { e.frame.save.performClick(None) };
            c.sheet().is_some() && c.snapshot().is_some_and(|s| s.tasks.is_empty())
        }),
        shoot(&output, "3-editor-error"),
        step("fill the form and save", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Task(e) = &*sheet else {
                return false;
            };
            e.minutes.setStringValue(&NSString::from_str("10"));
            e.title.setStringValue(&NSString::from_str("Pagar factura"));
            let today = chrono::Utc::now()
                .with_timezone(&crate::system::timezone())
                .date_naive();
            e.set_due(today + chrono::Duration::days(1));
            // SAFETY: a nil sender is valid for performClick.
            unsafe { e.frame.save.performClick(None) };
            true
        }),
        step("the sheet closes and the inbox is empty", |c| {
            c.sheet().is_none() && row_titles(c).is_empty() && task_is(c, |s| s == TaskState::Open)
        }),
        step("⌘Z undoes the conversion", |c| shortcut(c, "z")),
        step("the entry is back and there is no task", |c| {
            row_titles(c) == [TEXT] && c.snapshot().is_some_and(|s| s.tasks.is_empty())
        }),
        step("convert again", |c| {
            select_first(c) && shortcut(c, "t") && c.sheet().is_some()
        }),
        step("Return saves the sheet", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Task(e) = &*sheet else {
                return false;
            };
            e.title.setStringValue(&NSString::from_str("Pagar factura"));
            key(&e.frame.window, "\r", NSEventModifierFlags::empty())
                .is_some_and(|event| e.frame.window.performKeyEquivalent(&event))
        }),
        step("there is exactly one task", |c| {
            c.sheet().is_none() && task_is(c, |s| s == TaskState::Open)
        }),
        step("⌘1 shows it in Today", |c| shortcut(c, "1")),
        step("it is suggested, not planned", |c| {
            row_titles(c) == [strings::SUGGESTIONS, "Pagar factura"] && !has_plan(c)
        }),
        shoot(&output, "4-today-proposal"),
        step("use the proposed plan", |c| {
            press_card(c, |b| b == CardButton::UsePlan)
        }),
        step("it is the next action", |c| {
            has_plan(c) && card_text(c) == (strings::NEXT_ACTION.into(), "Pagar factura".into())
        }),
        step("⌘J helps to start", |c| {
            shortcut(c, "j") && c.sheet().is_some()
        }),
        shoot(&output, "5-stuck"),
        step("write the first step", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Stuck(s) = &*sheet else {
                return false;
            };
            s.answer
                .setStringValue(&NSString::from_str("Abrir la factura"));
            // SAFETY: a nil sender is valid for performClick.
            unsafe { s.frame.save.performClick(None) };
            true
        }),
        step("the step is now the next action", |c| {
            c.sheet().is_none() && card_text(c).1 == "Abrir la factura"
        }),
        // Programmatic selection skips `shouldSelectRow`, so clicking a heading
        // is not covered here.
        step("select the priority below the heading", |c| {
            let Some(ui) = c.ui() else { return false };
            ui.window.makeFirstResponder(Some(&ui.list));
            ui.list
                .selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(1), false);
            ui.list.selectedRow() == 1
        }),
        shoot(&output, "6-today-plan"),
        step("⌘K adjusts the plan", |c| {
            shortcut(c, "k") && c.sheet().is_some()
        }),
        shoot(&output, "7-adjust"),
        step("cancel with Escape", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let window = &sheet.frame().window;
            key(window, "\u{1b}", NSEventModifierFlags::empty())
                .is_some_and(|event| window.performKeyEquivalent(&event))
                && c.sheet().is_none()
        }),
        step("⌘D completes it", |c| shortcut(c, "d")),
        step("completed, in the plan too", |c| {
            task_is(c, |s| matches!(s, TaskState::Completed { .. }))
                && card_text(c).1 == strings::NOTHING_LEFT
        }),
        step("⌘3 and the Done filter", |c| {
            shortcut(c, "3");
            let Some(ui) = c.ui() else { return false };
            ui.filter.setSelectedSegment(1);
            // SAFETY: the control sends its own action to its own target.
            let _: bool = unsafe {
                msg_send![&*ui.filter, sendAction: ui.filter.action(), to: ui.filter.target().as_deref()]
            };
            row_titles(c) == ["Pagar factura"]
        }),
        step("⌘R reopens it", |c| select_first(c) && shortcut(c, "r")),
        step("open again", |c| task_is(c, |s| s == TaskState::Open)),
        step("⌘Z undoes the reopening", |c| shortcut(c, "z")),
        step("completed again", |c| {
            task_is(c, |s| matches!(s, TaskState::Completed { .. }))
        }),
        step(
            "⌘N focuses capture; ⌘Z undoes typing, not the task",
            |c| {
                let focused = shortcut(c, "n");
                let Some(ui) = c.ui() else { return false };
                type_text(&ui.window, "x");
                let undone = shortcut(c, "z");
                focused && undone && field(c).is_empty()
            },
        ),
        step("write a draft and press Escape", |c| {
            let Some(ui) = c.ui() else { return false };
            let first = ui.window.firstResponder();
            let editing = first.is_some_and(|r| r.downcast::<NSText>().is_ok());
            type_text(&ui.window, DRAFT);
            type_text(&ui.window, "\u{1b}");
            editing && field(c) == DRAFT
        }),
        step("the draft is stored", |c| status(c) == strings::DRAFT_KEPT),
        step("wait to be killed", |_| {
            println!("SMOKE READY");
            std::thread::sleep(Duration::from_secs(20));
            false
        }),
    ]
}

fn read_steps(output: PathBuf) -> Vec<Step> {
    vec![
        opened(),
        step("the draft survived the kill", |c| field(c) == DRAFT),
        step("task and original text survived the kill", |c| {
            let Some(s) = c.snapshot() else { return false };
            task_is(c, |s| matches!(s, TaskState::Completed { .. }))
                && s.inbox.len() == 1
                && s.inbox[0].text.as_str() == TEXT
                && s.inbox[0].state == InboxState::ConvertedToTask(s.tasks[0].id)
        }),
        appearance(true),
        step("⌘3 opens Tasks", |c| shortcut(c, "3")),
        step("⇧⌘N creates a task", |c| {
            shortcut(c, "N") && c.sheet().is_some()
        }),
        step("quitting does not discard an open form", |c| {
            NSApplication::sharedApplication(objc2::MainThreadOnly::mtm(c)).terminate(None);
            c.sheet().is_some()
        }),
        shoot(&output, "8-editor-dark"),
        step("save it", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Task(e) = &*sheet else {
                return false;
            };
            e.title
                .setStringValue(&NSString::from_str("Escribir a Ana"));
            // SAFETY: a nil sender is valid for performClick.
            unsafe { e.frame.save.performClick(None) };
            true
        }),
        step("listed", |c| {
            row_titles(c) == ["Escribir a Ana"] && select_first(c)
        }),
        shoot(&output, "9-tasks-dark"),
    ]
}

/// The script makes every insertion in the inbox fail before this phase.
fn fail_steps(output: PathBuf) -> Vec<Step> {
    vec![
        opened(),
        step("capture with a failing storage", |c| {
            let Some(ui) = c.ui() else { return false };
            ui.capture.setStringValue(&NSString::from_str(TEXT));
            // SAFETY: a nil sender is valid for performClick.
            unsafe { ui.capture_button.performClick(None) };
            true
        }),
        step("reported as not saved, and the text is kept", |c| {
            status(c).starts_with("No se ha guardado") && field(c) == TEXT
        }),
        shoot(&output, "10-failure"),
    ]
}
