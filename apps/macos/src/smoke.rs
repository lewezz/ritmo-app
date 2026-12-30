//! Smoke test of the real window, compiled only with the `smoke` feature.
//!
//! It runs inside the process and uses real key events, menus and controls
//! against a temporary profile. It does not replace a manual check of
//! VoiceOver, focus rings or the look of the window on screen.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::{NaiveTime, SubsecRound, Utc};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::runtime::AnyObject;
use objc2::{msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
    NSBitmapImageFileType, NSEvent, NSEventModifierFlags, NSEventType, NSMenu, NSText, NSView,
    NSWindow,
};
use objc2_foundation::{NSDictionary, NSIndexSet, NSPoint, NSString};
use ritmo_app::Command;
use ritmo_core::{InboxState, TaskDraft, TaskState, Title};

use crate::controller::{Controller, with_controller};
use crate::notifications::Permission;
use crate::presenter::CardButton;
use crate::sheet::Sheet;
use crate::strings;

const TEXT: &str = "Pay Íñigo’s bill — €20 for piñatas?";
const DRAFT: &str = "half written, ñ";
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
        "remind" => remind_steps(),
        "delivered" => delivered_steps(),
        "clean" => vec![clean()],
        "measure" => measure_steps(),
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
    shortcut_with(c, text, NSEventModifierFlags::empty())
}

fn shortcut_with(c: &Controller, text: &str, extra: NSEventModifierFlags) -> bool {
    let app = NSApplication::sharedApplication(objc2::MainThreadOnly::mtm(c));
    let (Some(ui), Some(menu)) = (c.ui(), app.mainMenu()) else {
        return false;
    };
    key(&ui.window, text, NSEventModifierFlags::Command | extra)
        .is_some_and(|event| menu.performKeyEquivalent(&event))
}

/// Some keys only work in the window that has the keyboard, and the system does
/// not take it from a person using another app. Then it is said, not faked.
fn has_keyboard(window: &NSWindow, what: &str) -> bool {
    if !window.isKeyWindow() {
        window.makeKeyWindow();
    }
    let has = window.isKeyWindow();
    if !has {
        println!("SKIP {what}: another app has the keyboard");
    }
    has
}

fn select_first(c: &Controller) -> bool {
    let Some(ui) = c.ui() else { return false };
    ui.window.makeFirstResponder(Some(&ui.list));
    ui.list
        .selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(0), false);
    ui.list.selectedRow() == 0
}

/// Fills the open event form, with times of today, and presses Save.
fn save_event(c: &Controller, title: Option<&str>, from: (u32, u32), to: (u32, u32)) -> bool {
    let Some(sheet) = c.sheet() else { return false };
    let Sheet::Event(e) = &*sheet else {
        return false;
    };
    let zone = crate::system::timezone();
    let today = chrono::Utc::now().with_timezone(&zone).date_naive();
    let at = |(hour, minute)| {
        let time = chrono::NaiveTime::from_hms_opt(hour, minute, 0).unwrap_or_default();
        ritmo_core::local_instant(today, time, zone)
    };
    if let Some(title) = title {
        e.title.setStringValue(&NSString::from_str(title));
    }
    e.set_span(at(from), at(to));
    // SAFETY: a nil sender is valid for performClick.
    unsafe { e.frame.save.performClick(None) };
    true
}

fn caption(c: &Controller) -> String {
    c.ui()
        .map(|ui| ui.caption.stringValue().to_string())
        .unwrap_or_default()
}

fn choose_filter(c: &Controller, index: isize) {
    let Some(ui) = c.ui() else { return };
    ui.filter.setSelectedSegment(index);
    // SAFETY: the control sends its own action to its own target.
    let _: bool = unsafe {
        msg_send![&*ui.filter, sendAction: ui.filter.action(), to: ui.filter.target().as_deref()]
    };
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
            type_text(&e.frame.window, "ten");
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
            e.title.setStringValue(&NSString::from_str("Pay the bill"));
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
            e.title.setStringValue(&NSString::from_str("Pay the bill"));
            if !has_keyboard(&e.frame.window, "Return") {
                return save_sheet(c);
            }
            key(&e.frame.window, "\r", NSEventModifierFlags::empty())
                .is_some_and(|event| e.frame.window.performKeyEquivalent(&event))
        }),
        step("there is exactly one task", |c| {
            c.sheet().is_none() && task_is(c, |s| s == TaskState::Open)
        }),
        step("⌘1 shows it in Today", |c| shortcut(c, "1")),
        step("it is suggested, not planned", |c| {
            row_titles(c) == [strings::SUGGESTIONS, "Pay the bill"] && !has_plan(c)
        }),
        shoot(&output, "4-today-proposal"),
        step("use the proposed plan", |c| {
            press_card(c, |b| b == CardButton::UsePlan)
        }),
        step("it is the next action", |c| {
            has_plan(c) && card_text(c) == (strings::NEXT_ACTION.into(), "Pay the bill".into())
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
                .setStringValue(&NSString::from_str("Open the bill"));
            // SAFETY: a nil sender is valid for performClick.
            unsafe { s.frame.save.performClick(None) };
            true
        }),
        step("the step is now the next action", |c| {
            c.sheet().is_none() && card_text(c).1 == "Open the bill"
        }),
        step("⌘L starts it", |c| shortcut(c, "l")),
        step("focusing hides the other rows", |c| {
            card_text(c) == (strings::FOCUSING.into(), "Open the bill".into())
                && row_titles(c).is_empty()
        }),
        shoot(&output, "5-focus"),
        step("pause", |c| press_card(c, |b| b == CardButton::Pause)),
        step("the rows are back", |c| {
            card_text(c).0 == strings::FOCUS_PAUSED && row_titles(c).len() == 2
        }),
        step("end the session", |c| {
            press_card(c, |b| b == CardButton::Finish)
        }),
        step("the task is still open", |c| {
            card_text(c).0 == strings::NEXT_ACTION && task_is(c, |s| s == TaskState::Open)
        }),
        step("⌥⌘L asks for how long", |c| {
            shortcut_with(c, "l", NSEventModifierFlags::Option) && c.sheet().is_some()
        }),
        shoot(&output, "5-timer"),
        step("start with the timer", save_sheet),
        step("the session has a planned time", |c| {
            c.sheet().is_none()
                && c.snapshot()
                    .and_then(|s| s.focus.clone())
                    .is_some_and(|f| f.planned_end().is_some())
        }),
        step("end it", |c| press_card(c, |b| b == CardButton::Finish)),
        step("it ended", |c| card_text(c).0 == strings::NEXT_ACTION),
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
        step("⌘B reserves time for it", |c| {
            shortcut(c, "b") && c.sheet().is_some()
        }),
        shoot(&output, "8-reserve"),
        step("save the block", |c| save_event(c, None, (15, 0), (15, 30))),
        step("the block belongs to the task", |c| {
            c.sheet().is_none()
                && c.snapshot().is_some_and(|s| {
                    s.events.len() == 1 && s.events[0].task() == Some(s.tasks[0].id)
                })
        }),
        step("⌘K again, with work hours", |c| {
            if !shortcut(c, "k") {
                return false;
            }
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Adjust(a) = &*sheet else {
                return false;
            };
            a.set_hours(0, 24 * 60);
            // SAFETY: a nil sender is valid for performClick.
            unsafe { a.frame.save.performClick(None) };
            true
        }),
        step("the plan knows how much is free", |c| {
            c.sheet().is_none()
                && c.snapshot().is_some_and(|s| {
                    s.today.hours.is_some() && s.today.proposal.open_minutes.is_some()
                })
        }),
        shoot(&output, "9-today-hours"),
        step("⌘D completes it", |c| shortcut(c, "d")),
        step("completed, in the plan too", |c| {
            task_is(c, |s| matches!(s, TaskState::Completed { .. }))
                && card_text(c).1 == strings::NOTHING_LEFT
        }),
        step("⌘3 and the Done filter", |c| {
            shortcut(c, "3");
            choose_filter(c, 1);
            row_titles(c) == ["Pay the bill"]
        }),
        step("⌘R reopens it", |c| select_first(c) && shortcut(c, "r")),
        step("open again", |c| task_is(c, |s| s == TaskState::Open)),
        step("⌘Z undoes the reopening", |c| shortcut(c, "z")),
        step("completed again", |c| {
            task_is(c, |s| matches!(s, TaskState::Completed { .. }))
        }),
        step("⌘4 opens the agenda", |c| {
            shortcut(c, "4");
            row_titles(c) == ["Pay the bill"] && !caption(c).is_empty()
        }),
        step("⌥⌘N creates an appointment", |c| {
            shortcut_with(c, "n", NSEventModifierFlags::Option) && c.sheet().is_some()
        }),
        step("an end before the start is rejected", |c| {
            save_event(c, Some("Dentist"), (13, 0), (12, 0))
                && c.sheet().is_some()
                && c.snapshot().is_some_and(|s| s.events.len() == 1)
        }),
        shoot(&output, "10-event-error"),
        step("fix it and save", |c| save_event(c, None, (12, 0), (13, 0))),
        step("listed by time", |c| {
            c.sheet().is_none() && row_titles(c) == ["Dentist", "Pay the bill"]
        }),
        step("capture an appointment", |c| {
            let Some(ui) = c.ui() else { return false };
            shortcut(c, "n");
            type_text(&ui.window, "Call Íñigo");
            type_text(&ui.window, "\r");
            true
        }),
        step("⇧⌘T converts it", |c| {
            shortcut(c, "2");
            row_titles(c) == ["Call Íñigo"]
                && select_first(c)
                && shortcut_with(c, "T", NSEventModifierFlags::Shift)
                && c.sheet().is_some()
        }),
        shoot(&output, "11-event-convert"),
        step("save it over the other one", |c| {
            save_event(c, None, (12, 30), (13, 30))
        }),
        step("the inbox is empty and the overlap is shown", |c| {
            if c.sheet().is_some() || !row_titles(c).is_empty() {
                return false;
            }
            shortcut(c, "4");
            let rows = c.screen().map(|s| s.rows.clone()).unwrap_or_default();
            rows.len() == 3 && rows[0].subtitle.ends_with(&strings::overlaps("Call Íñigo"))
        }),
        shoot(&output, "12-agenda-day"),
        step("⌥⌘→ and ⌥⌘T move through the dates", |c| {
            let today = caption(c);
            let next = shortcut_with(c, "\u{f703}", NSEventModifierFlags::Option);
            let moved = caption(c) != today && row_titles(c).is_empty();
            let back = shortcut_with(c, "t", NSEventModifierFlags::Option);
            next && moved && back && caption(c) == today
        }),
        step("the week has headings", |c| {
            choose_filter(c, 1);
            row_titles(c).len() == 4
        }),
        shoot(&output, "13-agenda-week"),
        step("⌘5 and a new project", |c| {
            shortcut(c, "5");
            let Some(ui) = c.ui() else { return false };
            // SAFETY: a nil sender is valid for performClick.
            unsafe { ui.create.performClick(None) };
            c.sheet().is_some()
        }),
        step("save the project", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Project(p) = &*sheet else {
                return false;
            };
            p.title.setStringValue(&NSString::from_str("Move house"));
            // SAFETY: a nil sender is valid for performClick.
            unsafe { p.frame.save.performClick(None) };
            true
        }),
        step("⌘O opens it", |c| {
            row_titles(c) == ["Move house"]
                && select_first(c)
                && shortcut(c, "o")
                && c.ui()
                    .is_some_and(|ui| ui.heading.stringValue().to_string() == "Move house")
        }),
        step("⌃⌘N writes a note in the project", |c| {
            shortcut_with(c, "n", NSEventModifierFlags::Control) && c.sheet().is_some()
        }),
        step("save the note", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Note(n) = &*sheet else {
                return false;
            };
            n.body
                .setString(&NSString::from_str("40 boxes, 30 × 30 cm"));
            // SAFETY: a nil sender is valid for performClick.
            unsafe { n.frame.save.performClick(None) };
            true
        }),
        step("the note is in the project", |c| {
            c.sheet().is_none() && row_titles(c) == [strings::PROJECT_NOTES, "40 boxes, 30 × 30 cm"]
        }),
        shoot(&output, "13-project"),
        step("⌘7 and a new routine", |c| {
            shortcut(c, "7");
            let Some(ui) = c.ui() else { return false };
            // SAFETY: a nil sender is valid for performClick.
            unsafe { ui.create.performClick(None) };
            c.sheet().is_some()
        }),
        step("save the routine with a reminder at 03:00", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Routine(r) = &*sheet else {
                return false;
            };
            r.cue
                .setStringValue(&NSString::from_str("I finish breakfast"));
            r.action.setStringValue(&NSString::from_str("review Today"));
            r.set_reminder(NaiveTime::from_hms_opt(3, 0, 0).unwrap_or_default());
            true
        }),
        shoot(&output, "14-routine"),
        step("send the routine", save_sheet),
        step("permission is asked and answered", |c| {
            c.sheet().is_none() && c.notifications().permission() == Permission::Allowed
        }),
        step("one reminder for each day is pending", |c| {
            routine_hours(c) == [3; 7]
        }),
        step("⌘E edits the routine", |c| {
            select_first(c) && shortcut(c, "e") && c.sheet().is_some()
        }),
        step("move the reminder to 04:00", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Routine(r) = &*sheet else {
                return false;
            };
            r.set_reminder(NaiveTime::from_hms_opt(4, 0, 0).unwrap_or_default());
            save_sheet(c)
        }),
        step("the reminders moved and were not duplicated", |c| {
            c.sheet().is_none() && routine_hours(c) == [4; 7]
        }),
        step("Today shows the routine", |c| {
            shortcut(c, "1");
            let titles = row_titles(c);
            titles.contains(&strings::TODAY_ROUTINES.to_owned())
        }),
        step("⌃⌘S skips it", |c| {
            let row = row_titles(c).iter().position(|title| title.contains(" → "));
            let (Some(ui), Some(row)) = (c.ui(), row) else {
                return false;
            };
            let row = NSIndexSet::indexSetWithIndex(row);
            ui.list.selectRowIndexes_byExtendingSelection(&row, false);
            shortcut_with(c, "s", NSEventModifierFlags::Control)
        }),
        step("skipping leaves nothing pending", |c| {
            c.snapshot()
                .is_some_and(|s| s.records.len() == 1 && s.tasks.len() == 1)
        }),
        shoot(&output, "15-today-routine"),
        step("⌘8 opens the review", |c| {
            shortcut(c, "8") && row_titles(c).contains(&strings::REVIEW_ROUTINES.to_owned())
        }),
        shoot(&output, "16-review"),
        step("finish the review", |c| {
            let Some(ui) = c.ui() else { return false };
            // SAFETY: a nil sender is valid for performClick.
            unsafe { ui.create.performClick(None) };
            true
        }),
        step("the review is noted", |c| {
            c.snapshot().is_some_and(|s| s.last_review.is_some())
        }),
        step("⌘F searches without accents", |c| {
            let opened = shortcut(c, "f");
            let Some(ui) = c.ui() else { return false };
            ui.search.setStringValue(&NSString::from_str("INIGO"));
            // SAFETY: the control sends its own action to its own target.
            let _: bool = unsafe {
                msg_send![&*ui.search, sendAction: ui.search.action(), to: ui.search.target().as_deref()]
            };
            opened && row_titles(c) == [strings::AGENDA, "Call Íñigo"]
        }),
        shoot(&output, "17-search"),
        step("export and back up", {
            let output = output.clone();
            move |c| {
                c.send(Command::Export(output.join("export.json")))
                    && c.send(Command::Backup(output.join("backup.sqlite3")))
            }
        }),
        step("both are confirmed", |c| status(c) == strings::BACKED_UP),
        step("capture something after the backup", |c| {
            c.send(Command::Capture("After the backup".into()))
        }),
        step("it is saved", |c| has_entry(c, "After the backup")),
        step("restore", {
            let output = output.clone();
            move |c| c.send(Command::Restore(output.join("backup.sqlite3")))
        }),
        step("the backup is back in the window", |c| {
            status(c) == strings::RESTORED
                && !has_entry(c, "After the backup")
                && c.snapshot().is_some_and(|s| !s.tasks.is_empty())
        }),
        shoot(&output, "18-restored"),
        step("focus on something without a task", |c| {
            c.send(Command::StartFocus(None, None))
        }),
        step("it is running in Today", |c| {
            card_text(c) == (strings::FOCUSING.into(), strings::FOCUS_FREE.into())
        }),
        // Undoing asks for the key window, and someone may be using the Mac.
        step(
            "⌘N focuses capture; ⌘Z undoes typing, not the task",
            |c| {
                let focused = shortcut(c, "n");
                let Some(ui) = c.ui() else { return false };
                if !has_keyboard(&ui.window, "⌘Z while typing") {
                    return focused;
                }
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

fn has_entry(c: &Controller, text: &str) -> bool {
    c.snapshot()
        .is_some_and(|s| s.inbox.iter().any(|item| item.text.as_str() == text))
}

/// Times with the data `scripts/measure.sh` prepares. Steps run every 30 ms,
/// so what waits for the storage is rounded up to that.
fn measure_steps() -> Vec<Step> {
    let captured = std::rc::Rc::new(std::cell::Cell::new(Instant::now()));
    let sent = captured.clone();
    let draw = |name: &'static str, key: &'static str| {
        step(name, move |c| {
            let start = Instant::now();
            let opened = shortcut(c, key);
            if let Some(ui) = c.ui() {
                ui.window.displayIfNeeded();
            }
            println!("TIME {name}: {} ms", start.elapsed().as_millis());
            opened
        })
    };
    vec![
        step("launch to usable window with data", |c| {
            if c.snapshot().is_none() {
                return false;
            }
            let started = std::env::var("RITMO_STARTED_MS").ok();
            if let Some(started) = started.and_then(|text| text.parse::<i64>().ok()) {
                let elapsed = Utc::now().timestamp_millis() - started;
                println!("TIME launch: {elapsed} ms");
            }
            true
        }),
        draw("draw Inbox", "2"),
        draw("draw Tasks", "3"),
        draw("draw Today", "1"),
        step("search", |c| {
            shortcut(c, "f");
            let Some(ui) = c.ui() else { return false };
            ui.search.setStringValue(&NSString::from_str("task"));
            let start = Instant::now();
            // SAFETY: the control sends its own action to its own target.
            let _: bool = unsafe {
                msg_send![&*ui.search, sendAction: ui.search.action(), to: ui.search.target().as_deref()]
            };
            ui.window.displayIfNeeded();
            println!("TIME search: {} ms", start.elapsed().as_millis());
            row_titles(c).len() > 1000
        }),
        step("capture", move |c| {
            let Some(ui) = c.ui() else { return false };
            ui.capture.setStringValue(&NSString::from_str("Measured"));
            sent.set(Instant::now());
            // SAFETY: a nil sender is valid for performClick.
            unsafe { ui.capture_button.performClick(None) };
            true
        }),
        step("capture is confirmed", move |c| {
            let done = status(c) == strings::CAPTURED;
            if done {
                let elapsed = captured.get().elapsed().as_millis();
                println!("TIME capture to confirmation: {elapsed} ms");
            }
            done
        }),
    ]
}

fn save_sheet(c: &Controller) -> bool {
    let Some(sheet) = c.sheet() else { return false };
    // SAFETY: a nil sender is valid for performClick.
    unsafe { sheet.frame().save.performClick(None) };
    true
}

/// Hours of the pending reminders of routines. Asks again for the next time.
fn routine_hours(c: &Controller) -> Vec<isize> {
    c.notifications().read_all();
    let pending = c.notifications().pending.borrow();
    let routines = pending
        .iter()
        .filter(|(key, _)| key.starts_with("routine:"));
    routines.map(|(_, hour)| *hour).collect()
}

/// Leaves a reminder for some seconds later and quits.
fn remind_steps() -> Vec<Step> {
    vec![
        step("reminders are allowed", |c| {
            c.snapshot().is_some() && c.notifications().permission() == Permission::Allowed
        }),
        step("create a task with a reminder", |c| {
            let Ok(title) = Title::new("Reminder of the smoke test") else {
                return false;
            };
            let mut draft = TaskDraft::titled(title);
            draft.remind_at = Some(Utc::now().trunc_subsecs(0) + chrono::Duration::seconds(6));
            c.send(Command::CreateTask(draft))
        }),
        step("the reminder is pending", |c| {
            c.notifications().read_all();
            let pending = c.notifications().pending.borrow();
            pending.iter().any(|(key, _)| key.starts_with("task:"))
        }),
        step("focus on something", |c| {
            c.send(Command::StartFocus(None, None))
        }),
        step("quit while focusing", |c| {
            card_text(c).0 == strings::FOCUSING
        }),
    ]
}

fn delivered_steps() -> Vec<Step> {
    vec![
        step("the reminder arrived once while the app was closed", |c| {
            c.notifications().read_all();
            let delivered = c.notifications().delivered.borrow();
            delivered
                .iter()
                .filter(|key| key.starts_with("task:"))
                .count()
                == 1
        }),
        step("quitting paused the session", |c| {
            card_text(c).0 == strings::FOCUS_PAUSED
        }),
        clean(),
    ]
}

/// Leaves nothing in the notification center of the user.
fn clean() -> Step {
    step("remove the reminders of the test", |c| {
        c.notifications().remove_all();
        c.notifications().read_all();
        c.snapshot().is_some()
    })
}

fn read_steps(output: PathBuf) -> Vec<Step> {
    vec![
        opened(),
        step("the draft survived the kill", |c| field(c) == DRAFT),
        step("task and original text survived the kill", |c| {
            let Some(s) = c.snapshot() else { return false };
            task_is(c, |s| matches!(s, TaskState::Completed { .. }))
                && s.inbox.len() == 2
                && s.inbox[0].text.as_str() == TEXT
                && s.inbox[0].state == InboxState::ConvertedToTask(s.tasks[0].id)
        }),
        step("the agenda survived the kill", |c| {
            c.snapshot().is_some_and(|s| {
                let titles: Vec<_> = s.events.iter().map(|e| e.content.title.as_str()).collect();
                titles == ["Dentist", "Call Íñigo", "Pay the bill"]
                    && s.inbox[1].state == InboxState::ConvertedToEvent(s.events[1].id)
            })
        }),
        step("the killed session is interrupted, not running", |c| {
            card_text(c).0 == strings::FOCUS_INTERRUPTED && c.send(Command::FinishFocus)
        }),
        step("the note and its project survived the kill", |c| {
            c.snapshot().is_some_and(|s| {
                s.notes.len() == 1 && s.notes[0].content.project == Some(s.projects[0].id)
            })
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
        shoot(&output, "14-editor-dark"),
        step("save it", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Task(e) = &*sheet else {
                return false;
            };
            e.title.setStringValue(&NSString::from_str("Write to Ana"));
            // SAFETY: a nil sender is valid for performClick.
            unsafe { e.frame.save.performClick(None) };
            true
        }),
        step("listed", |c| {
            row_titles(c) == ["Write to Ana"] && select_first(c)
        }),
        shoot(&output, "15-tasks-dark"),
        step("the menu of a row has all its actions", |c| {
            let menu = NSMenu::new(objc2::MainThreadOnly::mtm(c));
            c.show_row_menu(&menu, 0);
            let has = |title| menu.indexOfItemWithTitle(&NSString::from_str(title)) >= 0;
            has(strings::POSTPONE_UNTIL) && has(strings::START) && !has(strings::UNARCHIVE)
        }),
        step("⌥⌘P asks until when", |c| {
            shortcut_with(c, "p", NSEventModifierFlags::Option) && c.sheet().is_some()
        }),
        shoot(&output, "15-postpone-dark"),
        step("save the date", save_sheet),
        step("postponed one week", |c| {
            let Some(snapshot) = c.snapshot() else {
                return false;
            };
            let week = snapshot.today.date + chrono::Duration::days(7);
            c.sheet().is_none()
                && snapshot.tasks.iter().any(|task| {
                    let day = task.content.not_before;
                    day.is_some_and(|day| day.date == week)
                })
        }),
        step("⌘4 in the dark", |c| shortcut(c, "4")),
        shoot(&output, "15-agenda-dark"),
        step("smallest window", |c| {
            let Some(ui) = c.ui() else { return false };
            ui.window.setContentSize(ui.window.contentMinSize());
            shortcut(c, "1")
        }),
        shoot(&output, "20-small-today"),
        step("⌘8 in it", |c| shortcut(c, "8")),
        shoot(&output, "20-small-review"),
        step("⌘E edits an appointment", |c| {
            shortcut(c, "4");
            choose_filter(c, 0);
            select_first(c) && shortcut(c, "e") && c.sheet().is_some()
        }),
        step("make it repeat every week", |c| {
            let Some(sheet) = c.sheet() else { return false };
            let Sheet::Event(e) = &*sheet else {
                return false;
            };
            e.set_repeat(ritmo_core::Every::Week);
            true
        }),
        shoot(&output, "21-repeat-dark"),
        step("save it", save_sheet),
        step("it is there next week", |c| {
            if c.sheet().is_some() || c.snapshot().is_none() {
                return false;
            }
            let repeats = |s: &ritmo_app::Snapshot| s.events[0].content.repeat.is_some();
            c.snapshot().is_some_and(|s| repeats(&s)) && {
                choose_filter(c, 1);
                shortcut_with(c, "\u{f703}", NSEventModifierFlags::Option);
                row_titles(c).iter().any(|title| title == "Dentist")
            }
        }),
        shoot(&output, "21-next-week"),
        step("⌃⌘S skips that date", |c| {
            let rows = c.screen().map(|s| s.rows.clone()).unwrap_or_default();
            let row = rows.iter().position(|row| row.title == "Dentist");
            let (Some(ui), Some(row)) = (c.ui(), row) else {
                return false;
            };
            let index = NSIndexSet::indexSetWithIndex(row);
            ui.list.selectRowIndexes_byExtendingSelection(&index, false);
            shortcut_with(c, "s", NSEventModifierFlags::Control)
        }),
        step("only that date is gone", |c| {
            let gone = !row_titles(c).iter().any(|title| title == "Dentist");
            gone && c.snapshot().is_some_and(|s| !s.events[0].archived)
        }),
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
            status(c).starts_with(strings::NOT_SAVED) && field(c) == TEXT
        }),
        shoot(&output, "19-failure"),
    ]
}
