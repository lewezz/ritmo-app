//! Every text the user can read. English only for now; other languages
//! come later, so no text is written anywhere else.

use ritmo_app::{AppError, RepositoryError, UndoKind};
use ritmo_core::{DomainError, Every};

pub const APP_NAME: &str = "Ritmo";

pub const TODAY: &str = "Today";
pub const INBOX: &str = "Inbox";
pub const TASKS: &str = "Tasks";
pub const AGENDA: &str = "Agenda";
pub const PROJECTS: &str = "Projects";
pub const NOTES: &str = "Notes";
pub const ROUTINES: &str = "Routines";
pub const REVIEW: &str = "Review";
pub const SEARCH: &str = "Search";
pub const SECTIONS_LABEL: &str = "Sections";

pub const CAPTURE_PLACEHOLDER: &str = "What’s on your mind?";
pub const CAPTURE_LABEL: &str = "Quick capture";
pub const CAPTURE_BUTTON: &str = "Capture";

pub const PENDING: &str = "Pending";
pub const OPEN: &str = "Open";
pub const COMPLETED: &str = "Done";
pub const ARCHIVED: &str = "Archived";
pub const DAY: &str = "Day";
pub const WEEK: &str = "Week";
pub const ACTIVE: &str = "Active";
pub const ON_HOLD: &str = "On Hold";
pub const PAUSED: &str = "Paused";
pub const FILTER_LABEL: &str = "Show";

pub const SUGGESTIONS: &str = "Suggestions for today";
pub const ATTENTION: &str = "These obligations need attention";
pub const PROPOSAL: &str = "Proposal for today";
pub const RETURNING: &str = "You can pick up from today";
pub const NEXT_ACTION: &str = "Next action";
pub const PLAN_OF_TODAY: &str = "Today’s plan";
pub const NOTHING_FITS: &str = "No task fits in today’s time";
pub const NOTHING_AVAILABLE: &str = "No tasks are available today";
pub const NOTHING_AVAILABLE_TEXT: &str = "The ones you have are postponed or waiting.";
pub const NOTHING_FITS_TEXT: &str =
    "You can change the available time or define a shorter step for a task.";
pub const NOTHING_LEFT: &str = "Nothing left of what you chose for today";
pub const NOTHING_LEFT_TEXT: &str = "You can stop here or ask for another proposal.";
pub const REST_IS_SAFE: &str = "Everything else is still in Tasks, unchanged.";
pub const USE_PLAN: &str = "Use This Plan";
pub const ADJUST: &str = "Adjust My Plan…";
pub const INBOX_CAPTION: &str = "What you have captured and not clarified yet.";
pub const TASKS_CAPTION: &str = "All your tasks.";

pub const TODAY_AGENDA: &str = "Today’s agenda";
pub const AGENDA_ARCHIVED_CAPTION: &str = "Appointments and time blocks you archived.";
pub const EMPTY_DAY: &str = "Nothing is scheduled this day.";
pub const EMPTY_WEEK: &str = "Nothing is scheduled these seven days.";
pub const EMPTY_AGENDA_ARCHIVED: &str = "There are no archived appointments.";

pub const PROJECTS_CAPTION: &str = "Things that need more than one task.";
pub const PROJECT_CAPTION: &str = "Tasks and notes of this project.";
pub const NOTES_CAPTION: &str = "What you want to keep, not do.";
pub const ALL_PROJECTS: &str = "‹ All Projects";
pub const PROJECT_NOTES: &str = "Notes";
pub const PROJECT_OPEN: &str = "Open tasks";
pub const PROJECT_DONE: &str = "Done";
pub const SEARCH_PLACEHOLDER: &str = "Tasks, notes, projects, appointments…";
pub const SEARCH_CAPTION: &str = "Also finds what is done or archived. Accents do not matter.";
pub const EMPTY_SEARCH: &str = "Write one or more words.";
pub const NOTHING_FOUND: &str = "Nothing has all those words.";
pub const IS_ARCHIVED: &str = "archived";
pub const MENU_FIND: &str = "Find…";
pub const REVIEW_CAPTION: &str = "Optional and short: look at what helps and leave the rest.";
pub const EMPTY_REVIEW: &str = "There is nothing to review.";
pub const REVIEW_INBOX: &str = "Still in the inbox";
pub const REVIEW_DUE: &str = "Due in the next 7 days, or before";
pub const REVIEW_EVENTS: &str = "In the agenda for the next 7 days";
pub const REVIEW_PROJECTS: &str = "Projects without a next step";
pub const REVIEW_WAITING: &str = "Waiting for something";
pub const REVIEW_ROUTINES: &str = "Routines: do they still help?";
pub const FINISH_REVIEW: &str = "Finish Review";
pub const REVIEW_SAVED: &str = "Review noted.";
pub const FOCUSING: &str = "Focusing";
pub const FOCUS_PAUSED: &str = "Paused";
pub const FOCUS_INTERRUPTED: &str = "Interrupted";
pub const FOCUS_FREE: &str = "Focus session";
pub const FOCUS_INTERRUPTED_TEXT: &str =
    "Ritmo was closed or the Mac was asleep. That time is not counted.";
pub const FOCUS_REACHED: &str =
    "The time you planned is over. Go on or end the session, as you like.";
pub const FOCUS_REACHED_TITLE: &str = "The time you planned is over";
pub const FOCUS_CAPTION: &str = "The rest is hidden while you focus, except what needs attention.";
pub const FOCUS_ENDED: &str = "Session ended.";
pub const FOCUS_NOTE: &str =
    "You will be told when the time is over. Nothing is marked as done for you.";
pub const PAUSE: &str = "Pause";
pub const RESUME: &str = "Resume";
pub const END_SESSION: &str = "End Session";
pub const ROUTINES_CAPTION: &str = "When something happens, do something small.";
pub const EMPTY_ROUTINES: &str =
    "You have no routines.\nTie a small action to something you already do every day.";
pub const EMPTY_ROUTINES_PAUSED: &str = "No routine is paused.";
pub const EMPTY_ROUTINES_ARCHIVED: &str = "There are no archived routines.";
pub const TODAY_ROUTINES: &str = "Routines";
pub const SKIPPED: &str = "skipped";
pub const EVERY_DAY: &str = "every day";
pub const WORKING_DAYS: &str = "Monday to Friday";
/// From Monday to Sunday.
pub const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
pub const WITH_REMINDER: &str = "with a reminder";
pub const REMINDERS_DENIED: &str =
    "Reminders are off for Ritmo: see Ritmo › Reminder Settings. Everything is still shown here.";
pub const REMINDERS_NOT_ASKED: &str =
    "Reminders are not allowed yet: see Ritmo › Reminder Settings.";
pub const REMINDERS_UNAVAILABLE: &str = "There are no reminders in this test profile.";
pub const REMINDER_FAILED: &str = "The system did not accept a reminder.";
pub const REMINDER_PAST: &str = "Choose a time for the reminder that has not passed.";
pub const REMINDER_NEEDS_TIME: &str = "Choose a time to be reminded.";
pub const MENU_REMINDERS: &str = "Reminder Settings…";
pub const EMPTY_PROJECTS: &str =
    "You have no active projects.\nCreate one only if it helps: a task does not need a project.";
pub const EMPTY_PROJECTS_ON_HOLD: &str = "No project is on hold.";
pub const EMPTY_PROJECTS_COMPLETED: &str = "Projects you complete will appear here.";
pub const EMPTY_PROJECTS_ARCHIVED: &str = "There are no archived projects.";
pub const EMPTY_PROJECT: &str = "This project is empty.\nAdd its first task, or choose this project when editing a task or a note.";
pub const EMPTY_NOTES: &str = "You have no notes.";
pub const EMPTY_NOTES_ARCHIVED: &str = "There are no archived notes.";
pub const NO_NEXT_STEP: &str = "no next step yet";
pub const PROJECT_ON_HOLD: &str = "project on hold";

pub const EMPTY_TODAY: &str =
    "You have no open tasks.\nWrite whatever is on your mind above and press Return.";
pub const EMPTY_INBOX: &str = "The inbox is empty.\nWhat you capture will appear here.";
pub const EMPTY_INBOX_ARCHIVED: &str = "There are no archived entries.";
pub const EMPTY_TASKS_OPEN: &str = "You have no open tasks.";
pub const EMPTY_TASKS_COMPLETED: &str = "Tasks you mark as done will appear here.";
pub const EMPTY_TASKS_ARCHIVED: &str = "There are no archived tasks.";
pub const LOADING: &str = "Opening your data…";

pub const CONVERT: &str = "Make Task…";
pub const CONVERT_EVENT: &str = "Make Appointment…";
pub const CONVERT_NOTE: &str = "Make Note";
pub const OPEN_PROJECT: &str = "Show Project";
pub const NEW_NOTE: &str = "New Note…";
pub const START: &str = "Start";
pub const START_TIMED: &str = "Start with a Timer…";
pub const START_FREE: &str = "Focus Without a Task";
pub const SKIP: &str = "Skip";
pub const NEW_ROUTINE: &str = "New Routine…";
pub const NEW_PROJECT: &str = "New Project…";
pub const SCHEDULE: &str = "Reserve Time…";
pub const NEW_EVENT: &str = "New Appointment…";
pub const COMPLETE: &str = "Done";
pub const REOPEN: &str = "Reopen";
pub const EDIT: &str = "Edit…";
pub const ARCHIVE: &str = "Archive";
pub const UNARCHIVE: &str = "Restore";
pub const ADD_TODAY: &str = "Add to Today";
pub const REMOVE_TODAY: &str = "Remove from Today";
pub const MOVE_UP: &str = "Move Up";
pub const POSTPONE: &str = "Postpone to Tomorrow";
pub const POSTPONE_UNTIL: &str = "Postpone Until…";
pub const EDITOR_POSTPONE: &str = "Postpone Until";
pub const FIELD_POSTPONE: &str = "Bring it back on:";
pub const POSTPONE_NOTE: &str = "It is not suggested until then. Its deadline does not change, and you are still told when it is near.";
pub const POSTPONE_SAVE: &str = "Postpone";
pub const STUCK: &str = "Hard to Start";
pub const NEW_TASK: &str = "New Task…";

pub const EDITOR_CONVERT: &str = "Make Task";
pub const EDITOR_CREATE: &str = "New Task";
pub const EDITOR_EDIT: &str = "Edit Task";
pub const EDITOR_EVENT_CONVERT: &str = "Make Appointment";
pub const EDITOR_EVENT_CREATE: &str = "New Appointment";
pub const EDITOR_EVENT_EDIT: &str = "Edit Appointment";
pub const EDITOR_BLOCK_CREATE: &str = "Reserve Time";
pub const EDITOR_BLOCK_EDIT: &str = "Edit Time Block";
pub const FIELD_EVENT: &str = "Title:";
pub const FIELD_EVENT_HINT: &str = "“Dentist”, “Meeting with Ana”";
pub const FIELD_START: &str = "Starts:";
pub const FIELD_END: &str = "Ends:";
pub const EDITOR_NOTE_CREATE: &str = "New Note";
pub const EDITOR_NOTE_EDIT: &str = "Edit Note";
pub const EDITOR_PROJECT_CREATE: &str = "New Project";
pub const EDITOR_PROJECT_EDIT: &str = "Edit Project";
pub const FIELD_NOTE: &str = "Note:";
pub const FIELD_NOTE_TITLE_HINT: &str = "Optional";
pub const FIELD_PROJECT: &str = "Project:";
pub const FIELD_PROJECT_HINT: &str = "“Move house”";
pub const NO_PROJECT: &str = "None";
pub const FIELD_OUTCOME: &str = "Outcome:";
pub const FIELD_OUTCOME_HINT: &str = "Optional: how you will know it is finished";
pub const FIELD_STATE: &str = "State:";
pub const ON_HOLD_LONG: &str = "On hold: its tasks are not suggested";
pub const EDITOR_ROUTINE_CREATE: &str = "New Routine";
pub const EDITOR_ROUTINE_EDIT: &str = "Edit Routine";
pub const EDITOR_FOCUS: &str = "Start with a Timer";
pub const FIELD_FOCUS_TIME: &str = "Tell me after:";
pub const FIELD_CUE: &str = "When:";
pub const FIELD_CUE_HINT: &str = "“I finish breakfast”";
pub const FIELD_ACTION: &str = "Then:";
pub const FIELD_ACTION_HINT: &str = "“Review Today”";
pub const FIELD_MINIMUM: &str = "At least:";
pub const FIELD_MINIMUM_HINT: &str = "Optional, for a bad day: “Read the first line”";
pub const FIELD_WEEKDAYS: &str = "Days:";
pub const FIELD_TIME: &str = "Time:";
pub const FIELD_TIME_CHECK: &str = "Around";
pub const FIELD_REMIND_CHECK: &str = "Remind me";
pub const FIELD_ACTIVE_CHECK: &str = "Active";
pub const ROUTINE_NOTE: &str =
    "Ritmo cannot tell when this happens. It can only remind you at a time.";
pub const FIELD_REMINDER: &str = "Reminder:";
pub const FIELD_REMINDER_CHECK: &str = "Remind me on";
pub const FIELD_REPEAT: &str = "Repeat:";
pub const FIELD_REPEAT_END: &str = "Last date:";
pub const FIELD_REPEAT_END_CHECK: &str = "Until";
pub const NO_REPEAT: &str = "Never";
pub const REPEAT_NOTE: &str = "Changes apply to every date, also past ones. To cancel just one, select it in the agenda and choose Skip.";
pub const REPEAT_END_FIRST: &str = "The last date cannot be before the first one.";
pub const NO_REMINDER: &str = "None";
pub const AT_START: &str = "At the start";
pub const FIELD_ORIGINAL: &str = "Original text:";
pub const FIELD_TITLE: &str = "Task:";
pub const FIELD_TITLE_HINT: &str = "A verb and an object: “Call the dentist”";
pub const FIELD_NEXT: &str = "First step:";
pub const FIELD_NEXT_HINT: &str = "Optional: “Find the phone number”";
pub const FIELD_MINUTES: &str = "Duration:";
pub const FIELD_MINUTES_HINT: &str = "Optional, in minutes";
pub const FIELD_DUE: &str = "Deadline:";
pub const FIELD_DUE_CHECK: &str = "Due on";
pub const FIELD_DUE_TIME: &str = "Deadline time";
pub const FIELD_DUE_TIME_CHECK: &str = "at";
pub const FIELD_DETAILS: &str = "Notes:";
pub const FIELD_IMPORTANT: &str = "Priority:";
pub const FIELD_IMPORTANT_CHECK: &str = "Important";
pub const FIELD_NOT_BEFORE: &str = "Postponed:";
pub const FIELD_NOT_BEFORE_CHECK: &str = "Don’t suggest until";
pub const FIELD_WAITING: &str = "Waiting for:";
pub const FIELD_WAITING_HINT: &str = "Optional: “Ana to send the contract”";

pub const ADJUST_TITLE: &str = "Adjust My Plan";
pub const ADJUST_TEXT: &str = "What you added or moved is kept and the rest is proposed again. No deadline or appointment changes.";
pub const FIELD_CAPACITY: &str = "Available time:";
pub const FIELD_CAPACITY_HINT: &str = "Minutes for tasks today";
pub const FIELD_MINIMAL: &str = "Minimal day:";
pub const FIELD_MINIMAL_CHECK: &str = "Just one priority";
pub const FIELD_HOURS: &str = "Work hours:";
pub const FIELD_HOURS_CHECK: &str = "Only between";
pub const FIELD_HOURS_AND: &str = "and";
pub const FIELD_HOURS_START: &str = "Start of the work hours";
pub const FIELD_HOURS_END: &str = "End of the work hours";
pub const HOURS_TEXT: &str =
    "With work hours, your appointments are subtracted from the available time.";
pub const ADJUST_SAVE: &str = "Propose Plan";
pub const INVALID_CAPACITY: &str = "Write the available time in minutes; it can be 0.";

pub const STUCK_REASON: &str = "What makes it hard?";
pub const STUCK_NEEDS_TEXT: &str = "Write something or press Cancel.";

pub const DONT_KNOW_HOW: &str = "I don’t know how to start";
pub const NO_TIME: &str = "I don’t have time";
pub const TIRED: &str = "I’m tired";
pub const MISSING: &str = "I’m missing something";
pub const OTHER: &str = "Something else";
pub const ASK_FIRST_STEP: &str =
    "What would the first step be? The smaller and more concrete, the better: “Open the document”.";
pub const ASK_SHORT_STEP: &str =
    "Which part could you do in a few minutes? It will be the next step of the task.";
pub const OFFER_TOMORROW: &str = "You can leave it for tomorrow. No deadline changes: if it is due before, you will still see it in Today.";
pub const ASK_MISSING: &str = "What are you missing? The task will wait and will not be suggested until you clear it in Edit.";
pub const SAVE_STEP: &str = "Save Step";
pub const SAVE_WAITING: &str = "Leave Waiting";

pub const SAVE: &str = "Save";
pub const CANCEL: &str = "Cancel";
pub const INVALID_MINUTES: &str = "The duration must be a number of minutes.";

pub const SHEET_OPEN: &str = "Save or cancel these changes before quitting.";
pub const SAVING: &str = "Saving…";
pub const SAVED: &str = "Saved.";
pub const CAPTURED: &str = "Saved to the inbox.";
pub const DRAFT_KEPT: &str = "Draft saved.";
pub const UNDONE: &str = "Action undone.";
pub const WORKER_STOPPED: &str =
    "Not saved: the storage is not available. Quit and open Ritmo again.";

pub const OPEN_FAILED: &str = "Your data could not be opened";
pub const MENU_EXPORT: &str = "Export as JSON…";
pub const MENU_BACKUP: &str = "Back Up…";
pub const MENU_RESTORE: &str = "Restore Backup…";
pub const EXPORTED: &str = "Exported. The file contains everything you wrote and is not encrypted.";
pub const BACKED_UP: &str = "Backup saved. It contains everything you wrote and is not encrypted.";
pub const RESTORED: &str = "Backup restored. The previous data was kept in the Backups folder.";
pub const NOT_COPIED: &str = "No file was written.";
pub const NOT_RESTORED: &str = "Nothing was replaced.";
pub const RESTORE_TITLE: &str = "Replace all your data with this backup?";
pub const RESTORE_TEXT: &str = "Everything in Ritmo now will be replaced; nothing is merged. A copy of the current data will be kept first, in the Backups folder next to it.";
pub const RESTORE: &str = "Restore";
pub const CANCEL_RESTORE: &str = "Cancel";
pub const RETRY: &str = "Try Again";
pub const QUIT: &str = "Quit";
pub const DRAFT_LOST_TITLE: &str = "The draft could not be saved";
pub const QUIT_ANYWAY: &str = "Quit Without Saving";
pub const KEEP_OPEN: &str = "Stay in Ritmo";

pub const MENU_ABOUT: &str = "About Ritmo";
pub const MENU_HIDE: &str = "Hide Ritmo";
pub const MENU_HIDE_OTHERS: &str = "Hide Others";
pub const MENU_SHOW_ALL: &str = "Show All";
pub const MENU_QUIT: &str = "Quit Ritmo";
pub const MENU_FILE: &str = "File";
pub const MENU_CAPTURE: &str = "New Capture";
pub const MENU_CLOSE: &str = "Close Window";
pub const MENU_EDIT: &str = "Edit";
pub const MENU_UNDO: &str = "Undo";
pub const MENU_UNDO_TYPING: &str = "Undo Typing";
pub const MENU_REDO: &str = "Redo Typing";
pub const MENU_CUT: &str = "Cut";
pub const MENU_COPY: &str = "Copy";
pub const MENU_PASTE: &str = "Paste";
pub const MENU_SELECT_ALL: &str = "Select All";
pub const MENU_ITEM: &str = "Item";
pub const MENU_VIEW: &str = "View";
pub const PREVIOUS: &str = "Previous Dates";
pub const NEXT: &str = "Next Dates";
pub const GO_TODAY: &str = "Go to Today";
pub const MENU_FULL_SCREEN: &str = "Toggle Full Screen";
pub const MENU_WINDOW: &str = "Window";
pub const MENU_MINIMIZE: &str = "Minimize";

pub const DUE_TODAY: &str = "due today";
pub const DUE_TOMORROW: &str = "due tomorrow";

pub fn minutes(minutes: u16) -> String {
    format!("{minutes} min")
}

pub fn due_on(date: &str) -> String {
    format!("due on {date}")
}

pub fn was_due_on(date: &str) -> String {
    format!("was due on {date}")
}

pub fn completed_on(date: &str) -> String {
    format!("done on {date}")
}

pub fn captured_on(date: &str) -> String {
    format!("captured on {date}")
}

pub fn first_step(step: &str) -> String {
    format!("First step: {step}")
}

pub fn waiting_for(what: &str) -> String {
    format!("waiting for: {what}")
}

pub fn postponed_until(date: &str) -> String {
    format!("postponed until {date}")
}

pub const IMPORTANT: &str = "important";
pub const FITS_TODAY: &str = "fits today";
pub const DONE: &str = "done";
pub const IN_PLAN: &str = "in today’s plan";
pub const DOES_NOT_FIT: &str = "does not fit in today’s time";
pub const NO_GAP: &str = "no free gap long enough today";
pub const APPOINTMENT: &str = "appointment";
pub const BLOCK: &str = "time block";
pub const NOT_SELECTED: &str = "not in today’s plan";

pub fn provisional_minutes(minutes: u16) -> String {
    format!("{minutes} min assumed")
}

pub fn priorities(count: usize, max: usize) -> String {
    format!("Your priorities ({count} of {max})")
}

pub fn proposal_title(tasks: usize, minutes: u32) -> String {
    match tasks {
        1 => format!("1 task · {minutes} min"),
        _ => format!("{tasks} tasks · {minutes} min"),
    }
}

pub fn routine(cue: &str, action: &str) -> String {
    format!("{cue} → {action}")
}

/// Minutes worked and, if there is one, the planned time.
pub fn focus_time(minutes: u32, planned: Option<u16>) -> String {
    match planned {
        Some(planned) => format!("{minutes} of {planned} min"),
        None => format!("{minutes} min"),
    }
}

pub fn last_review(date: &str) -> String {
    format!("Last review: {date}. {REVIEW_CAPTION}")
}

/// Neutral on purpose: neither a score nor a goal.
pub fn routine_week(done: usize, skipped: usize) -> String {
    match (done, skipped) {
        (0, 0) => "nothing noted in the last 7 days".to_owned(),
        (done, 0) => format!("done {done} in the last 7 days"),
        (0, skipped) => format!("skipped {skipped} in the last 7 days"),
        _ => format!("done {done} and skipped {skipped} in the last 7 days"),
    }
}

pub fn found(count: usize) -> String {
    match count {
        1 => "1 result".to_owned(),
        n => format!("{n} results"),
    }
}

pub fn at_least(minimum: &str) -> String {
    format!("at least: {minimum}")
}

pub fn around(time: &str) -> String {
    format!("around {time}")
}

pub fn reminder(moment: &str) -> String {
    format!("reminder: {moment}")
}

pub fn starts_at(time: &str) -> String {
    format!("Starts at {time}")
}

pub fn every(every: Every) -> &'static str {
    match every {
        Every::Day => "every day",
        Every::Week => "every week",
        Every::TwoWeeks => "every 2 weeks",
    }
}

pub fn before_start(minutes: u16) -> String {
    match minutes {
        0 => AT_START.to_owned(),
        60 => "1 hour before".to_owned(),
        1440 => "1 day before".to_owned(),
        n if n % 60 == 0 => format!("{} hours before", n / 60),
        n => format!("{n} minutes before"),
    }
}

pub fn next_step(title: &str) -> String {
    format!("next: {title}")
}

pub fn open_tasks(count: usize) -> String {
    match count {
        1 => "1 open task".to_owned(),
        n => format!("{n} open tasks"),
    }
}

pub fn in_project(title: &str) -> String {
    format!("in “{title}”")
}

pub fn edited_on(date: &str) -> String {
    format!("edited on {date}")
}

pub fn time_range(start: &str, end: &str) -> String {
    format!("{start}–{end}")
}

pub fn day_range(start: &str, end: &str) -> String {
    format!("{start} – {end}")
}

pub fn at_time(day: &str, time: &str) -> String {
    format!("{day} at {time}")
}

pub fn overlaps(title: &str) -> String {
    format!("overlaps “{title}”")
}

pub fn reserved(range: &str) -> String {
    format!("reserved {range}")
}

pub fn could_be(range: &str) -> String {
    format!("could be {range}")
}

/// `open` is the free time within the work hours, if there are any; `booked`,
/// the time already taken by appointments and blocks.
pub fn proposal_text(
    capacity: u16,
    budget: u16,
    deferred: usize,
    open: Option<u16>,
    booked: u16,
) -> String {
    let base = match open {
        Some(open) => format!(
            "You have {capacity} min available and {open} free in your work hours: up to {budget} are planned."
        ),
        None if booked > 0 => format!(
            "Up to {budget} of your {capacity} available minutes are planned. The {booked} min in your agenda are not subtracted: set your work hours to do it."
        ),
        None => format!("Up to {budget} of your {capacity} available minutes are planned."),
    };
    match deferred {
        0 => base,
        1 => format!("{base} 1 task does not fit today."),
        n => format!("{base} {n} tasks do not fit today."),
    }
}

pub fn over_budget(minutes: i32) -> String {
    format!("What you chose exceeds the plannable time by {minutes} min. You can adjust it.")
}

pub fn undo(kind: UndoKind) -> String {
    let action = match kind {
        UndoKind::Capture => "Capture",
        UndoKind::Convert => "Make Task",
        UndoKind::ConvertToEvent => "Make Appointment",
        UndoKind::ConvertToNote => "Make Note",
        UndoKind::CreateNote => "New Note",
        UndoKind::CreateRoutine => "New Routine",
        UndoKind::MarkRoutine => "Routine",
        UndoKind::CreateProject => "New Project",
        UndoKind::CompleteProject => "Complete Project",
        UndoKind::ReopenProject => "Reopen Project",
        UndoKind::CreateEvent => "New in Agenda",
        UndoKind::CreateTask => "New Task",
        UndoKind::Edit => "Edit",
        UndoKind::CompleteTask => "Done",
        UndoKind::ReopenTask => "Reopen",
        UndoKind::Archive => "Archive",
        UndoKind::Unarchive => "Restore",
        UndoKind::Postpone => "Postpone",
        UndoKind::ChangePlan => "Plan Change",
    };
    format!("{MENU_UNDO} {action}")
}

pub const NOT_SAVED: &str = "Not saved.";

pub fn not_copied(error: &AppError) -> String {
    format!("{NOT_COPIED} {}", self::error(error))
}

pub fn not_restored(error: &AppError) -> String {
    format!("{NOT_RESTORED} {}", self::error(error))
}

pub fn not_saved(error: &AppError) -> String {
    format!("{NOT_SAVED} {}", self::error(error))
}

pub fn draft_lost(draft: &str) -> String {
    format!("If you quit now, this text will be lost:\n\n{draft}")
}

pub fn error(error: &AppError) -> String {
    match error {
        AppError::Domain(e) => domain_error(e),
        AppError::NotFound => "That item no longer exists.".into(),
        AppError::DailyBackup(e) => {
            format!(
                "The automatic backup of today could not be made. {}",
                repository_error(e)
            )
        }
        AppError::NothingToUndo => "There is nothing to undo.".into(),
        AppError::Repository(e) => repository_error(e),
    }
}

fn repository_error(error: &RepositoryError) -> String {
    match error {
        RepositoryError::Conflict => {
            "That item has changed since then and was left as it is.".into()
        }
        RepositoryError::NewerSchema { .. } => {
            "The data comes from a newer version of Ritmo. Update the app; nothing was modified."
                .into()
        }
        RepositoryError::Corrupt(detail) => format!(
            "The data file is damaged or does not belong to Ritmo. It was not modified. ({detail})"
        ),
        RepositoryError::OwnFile => "That is the file Ritmo is using. Choose another one.".into(),
        RepositoryError::Storage(detail) => {
            format!("Check the disk space and the permissions of the folder. ({detail})")
        }
    }
}

pub fn domain_error(error: &DomainError) -> String {
    match error {
        DomainError::EmptyText => "Write something before saving.".into(),
        DomainError::EmptyTitle => "A title is needed.".into(),
        DomainError::TitleTooLong { max } => {
            format!("The title cannot be longer than {max} characters; use the notes for the rest.")
        }
        DomainError::EstimateOutOfRange { max } => {
            format!("The duration must be between 1 and {max} minutes.")
        }
        DomainError::CapacityOutOfRange { max } => {
            format!("The available time must be between 0 and {max} minutes.")
        }
        DomainError::PlanFull { max } => {
            format!("Today already has {max} priorities. Remove one to add another.")
        }
        DomainError::SessionOpen => {
            "There is already a focus session. End it in Today first.".to_owned()
        }
        DomainError::NoWeekdays => "Choose at least one day.".to_owned(),
        DomainError::EndsBeforeStart => "The end must be after the start.".into(),
        DomainError::InvalidTransition => {
            "That action is not possible in the current state of the item.".into()
        }
    }
}
