//! Application delegate: connects the window, the editor and the storage worker.
//!
//! AppKit may call back synchronously from almost any method, so no `RefCell`
//! borrow is ever held while calling it: values are copied out first.

use std::cell::{Cell, OnceCell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use block2::RcBlock;
use chrono::{Duration, NaiveDate, NaiveTime, Utc};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSAlert, NSAlertFirstButtonReturn, NSAlertSecondButtonReturn, NSAlertStyle,
    NSApplication, NSApplicationDelegate, NSApplicationTerminateReply, NSColor, NSControl,
    NSControlTextEditingDelegate, NSMenu, NSMenuDelegate, NSMenuItem, NSMenuItemValidation,
    NSModalResponse, NSTableColumn, NSTableView, NSTableViewDataSource, NSTableViewDelegate,
    NSText, NSTextField, NSTextFieldDelegate, NSTextView, NSView, NSWorkspace,
};
use objc2_foundation::{
    NSIndexSet, NSInteger, NSNotification, NSObject, NSString, NSURL, NSUndoManager,
};
use ritmo_app::{
    AppError, Command, Event, RecordId, RepositoryError, Snapshot, SystemClock, Worker,
};
use ritmo_core::{
    LocalDay, ProjectId, ProjectState, RoutineMark, TimeSpan, Timestamp, local_instant,
};
use ritmo_storage::SqliteRepository;

use crate::editor::Editor;
use crate::event_editor::EventEditor;
use crate::forms::{FocusEditor, NoteEditor, PostponeEditor, ProjectEditor, RoutineEditor};
use crate::notifications::{Notice, Notifications, Permission};
use crate::presenter::{self, Action, CardButton, RowId, Screen, Section, View};
use crate::sheet::{Adjust, Sheet, Stuck};
use crate::system::{self, SystemDates};
use crate::window::{self, MainWindow};
use crate::{menu, strings};

const DATABASE: &str = "ritmo.sqlite3";
/// How often the time and the date are looked at while the app is open.
const CLOCK_TICK: std::time::Duration = std::time::Duration::from_secs(60);

thread_local! {
    /// Set once on the main thread. Keeps the controller alive for the whole
    /// process, which makes it a valid weak target for every control.
    static CONTROLLER: OnceCell<Retained<Controller>> = const { OnceCell::new() };
}

pub struct Ivars {
    data_dir: Option<PathBuf>,
    ui: OnceCell<MainWindow>,
    worker: RefCell<Option<Worker>>,
    snapshot: RefCell<Option<Rc<Snapshot>>>,
    screen: RefCell<Option<Rc<Screen>>>,
    section: Cell<Section>,
    filters: [Cell<usize>; Section::ALL.len()],
    /// First date shown in the agenda. `None` follows the current one.
    agenda_day: Cell<Option<NaiveDate>>,
    /// Shown in the section of projects instead of the list.
    project: Cell<Option<ProjectId>>,
    sheet: RefCell<Option<Rc<Sheet>>>,
    /// The open sheet sent its command and waits for the result.
    submitted: Cell<bool>,
    /// Text of the capture being saved, to avoid sending it twice.
    capturing: RefCell<Option<String>>,
    /// Last draft known to be in storage.
    stored_draft: RefCell<String>,
    quitting: Cell<bool>,
    notifications: OnceCell<Notifications>,
    /// Reminders the data asks for, whether they are allowed or not.
    notices: RefCell<Vec<Notice>>,
    /// The last command added some of them.
    new_notices: Cell<bool>,
    /// True while the table is refreshed by the program, not by the user.
    refreshing: Cell<bool>,
}

define_class!(
    // SAFETY:
    // - NSObject has no subclassing requirements.
    // - `Controller` does not implement `Drop`.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct Controller;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for Controller {}

    // SAFETY: the signatures match the protocol.
    unsafe impl NSApplicationDelegate for Controller {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            let mtm = self.mtm();
            let app = NSApplication::sharedApplication(mtm);
            menu::install(&app, self, mtm);
            self.notifications().read_permission();
            let ui = self.ivars().ui.get_or_init(|| MainWindow::new(self, mtm));
            self.select_section(Section::Today);
            self.render();
            ui.window.makeKeyAndOrderFront(None);
            app.activate();
            self.open_storage(None);
            schedule_tick();
        }

        #[unsafe(method(applicationDidBecomeActive:))]
        fn did_become_active(&self, _notification: &NSNotification) {
            // The user may come back from allowing the reminders.
            self.notifications().read_permission();
            // The date may have changed since the last time.
            if self.ivars().snapshot.borrow().is_some() {
                self.send(Command::Refresh);
            }
        }

        #[unsafe(method(applicationDidResignActive:))]
        fn did_resign_active(&self, _notification: &NSNotification) {
            self.save_draft();
        }

        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn quits_with_window(&self, _app: &NSApplication) -> bool {
            true
        }

        #[unsafe(method(applicationSupportsSecureRestorableState:))]
        fn secure_state(&self, _app: &NSApplication) -> bool {
            true
        }

        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _app: &NSApplication) -> NSApplicationTerminateReply {
            // Quitting must not discard a form without saying so.
            if let Some(sheet) = self.sheet() {
                sheet.frame().show_error(strings::SHEET_OPEN);
                return NSApplicationTerminateReply::TerminateCancel;
            }
            // Nobody is focusing on something with the app closed.
            let focusing = self.snapshot().and_then(|s| s.focus.clone());
            if focusing.is_some_and(|session| session.is_running()) {
                self.send(Command::PauseFocus);
            }
            // Also waits for the commands sent before: the worker is serial.
            if self.ivars().snapshot.borrow().is_none() || !self.send(self.draft_command()) {
                return NSApplicationTerminateReply::TerminateNow;
            }
            self.ivars().quitting.set(true);
            NSApplicationTerminateReply::TerminateLater
        }
    }

    // SAFETY: the signature matches the protocol.
    unsafe impl NSMenuDelegate for Controller {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            if let Some(ui) = self.ui() {
                self.show_row_menu(menu, ui.list.clickedRow());
            }
        }
    }

    // SAFETY: the signature matches the protocol.
    unsafe impl NSMenuItemValidation for Controller {
        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            self.validate(item)
        }
    }

    // SAFETY: the signature matches the protocol.
    unsafe impl NSTableViewDataSource for Controller {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, table: &NSTableView) -> NSInteger {
            if self.is_sidebar(table) {
                return Section::ALL.len() as NSInteger;
            }
            self.screen().map_or(0, |s| s.rows.len() as NSInteger)
        }
    }

    // SAFETY: the signatures match the protocol.
    unsafe impl NSTableViewDelegate for Controller {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view_for_row(
            &self,
            table: &NSTableView,
            _column: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> Option<Retained<NSView>> {
            usize::try_from(row)
                .ok()
                .and_then(|row| self.cell(table, row))
        }

        #[unsafe(method(tableView:shouldSelectRow:))]
        fn should_select(&self, table: &NSTableView, row: NSInteger) -> bool {
            self.is_sidebar(table) || self.row_id(row).is_some()
        }

        #[unsafe(method(tableView:heightOfRow:))]
        fn row_height(&self, table: &NSTableView, row: NSInteger) -> f64 {
            if self.is_sidebar(table) || self.row_id(row).is_none() {
                28.0
            } else {
                44.0
            }
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_changed(&self, notification: &NSNotification) {
            let table = notification
                .object()
                .and_then(|object| object.downcast::<NSTableView>().ok());
            let Some(table) = table else { return };
            if self.ivars().refreshing.get() {
                return;
            }
            if self.is_sidebar(&table) {
                let selected = usize::try_from(table.selectedRow()).ok();
                if let Some(section) = selected.and_then(|row| Section::ALL.get(row)) {
                    self.ivars().section.set(*section);
                    self.ivars().project.set(None);
                    self.render();
                }
            } else {
                self.render_actions();
            }
        }
    }

    // SAFETY: the signature matches the protocol.
    unsafe impl NSControlTextEditingDelegate for Controller {
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn do_command(&self, _control: &NSControl, _text: &NSTextView, command: Sel) -> bool {
            if command == sel!(insertNewline:) {
                self.capture();
                true
            } else if command == sel!(cancelOperation:) {
                // The text stays in the field and in storage.
                self.save_draft();
                if let Some(ui) = self.ui() {
                    ui.window.makeFirstResponder(Some(&ui.list));
                }
                true
            } else {
                false
            }
        }
    }

    // SAFETY: the protocol has no required methods.
    unsafe impl NSTextFieldDelegate for Controller {}

    /// Actions of buttons and menus.
    impl Controller {
        #[unsafe(method(submitCapture:))]
        fn submit_capture(&self, _sender: Option<&AnyObject>) {
            self.capture();
        }

        #[unsafe(method(focusCapture:))]
        fn focus_capture(&self, _sender: Option<&AnyObject>) {
            if let Some(ui) = self.ui() {
                ui.window.makeKeyAndOrderFront(None);
                ui.window.makeFirstResponder(Some(&ui.capture));
            }
        }

        #[unsafe(method(showSection:))]
        fn show_section(&self, sender: &NSMenuItem) {
            let index = usize::try_from(sender.tag()).ok();
            if let Some(section) = index.and_then(|i| Section::ALL.get(i)) {
                self.select_section(*section);
            }
        }

        #[unsafe(method(changeFilter:))]
        fn change_filter(&self, _sender: Option<&AnyObject>) {
            if let Some(ui) = self.ui()
                && let Ok(filter) = usize::try_from(ui.filter.selectedSegment())
            {
                self.filter().set(filter);
                self.render();
            }
        }

        /// Sent by buttons and menu items, whose tag is an index of `Action::ALL`.
        #[unsafe(method(performRowAction:))]
        fn perform_row_action(&self, sender: &AnyObject) {
            // SAFETY: NSControl and NSMenuItem both implement `tag`.
            let tag: NSInteger = unsafe { msg_send![sender, tag] };
            let action = usize::try_from(tag).ok().and_then(|i| Action::ALL.get(i));
            if let Some(action) = action {
                self.perform(*action);
            }
        }

        /// Double click: open the row, whatever that means in this screen.
        #[unsafe(method(openRow:))]
        fn open_row(&self, _sender: Option<&AnyObject>) {
            for action in [Action::Convert, Action::Open, Action::Edit] {
                if self.actions().contains(&action) {
                    return self.perform(action);
                }
            }
        }

        #[unsafe(method(newTask:))]
        fn new_task(&self, _sender: Option<&AnyObject>) {
            self.create_in(Section::Tasks);
        }

        #[unsafe(method(newNote:))]
        fn new_note(&self, _sender: Option<&AnyObject>) {
            self.create_in(Section::Notes);
        }

        #[unsafe(method(newProject:))]
        fn new_project(&self, _sender: Option<&AnyObject>) {
            self.create_in(Section::Projects);
        }

        /// The button of the section.
        #[unsafe(method(newItem:))]
        fn new_item(&self, _sender: Option<&AnyObject>) {
            self.create_in(match self.ivars().section.get() {
                // Inside a project, what is missing is usually a task.
                Section::Projects if self.ivars().project.get().is_some() => Section::Tasks,
                section => section,
            });
        }

        #[unsafe(method(newRoutine:))]
        fn new_routine(&self, _sender: Option<&AnyObject>) {
            self.create_in(Section::Routines);
        }

        #[unsafe(method(reminderSettings:))]
        fn reminder_settings(&self, _sender: Option<&AnyObject>) {
            if self.notifications().permission() == Permission::NotAsked {
                return self.notifications().ask_permission();
            }
            // The same page the system opens from its own alerts.
            let page = "x-apple.systempreferences:com.apple.Notifications-Settings.extension";
            if let Some(url) = NSURL::URLWithString(&NSString::from_str(page)) {
                NSWorkspace::sharedWorkspace().openURL(&url);
            }
        }

        #[unsafe(method(find:))]
        fn find(&self, _sender: Option<&AnyObject>) {
            self.select_section(Section::Search);
            if let Some(ui) = self.ui() {
                ui.window.makeKeyAndOrderFront(None);
                ui.window.makeFirstResponder(Some(&ui.search));
            }
        }

        #[unsafe(method(searchChanged:))]
        fn search_changed(&self, _sender: Option<&AnyObject>) {
            self.render();
        }

        #[unsafe(method(closeProject:))]
        fn close_project(&self, _sender: Option<&AnyObject>) {
            self.ivars().project.set(None);
            self.render();
        }

        #[unsafe(method(newEvent:))]
        fn new_event(&self, _sender: Option<&AnyObject>) {
            self.create_in(Section::Agenda);
        }

        /// Sent by buttons and menu items, whose tag is -1, 0 or 1.
        #[unsafe(method(moveAgenda:))]
        fn move_agenda(&self, sender: &AnyObject) {
            // SAFETY: NSControl and NSMenuItem both implement `tag`.
            let direction: NSInteger = unsafe { msg_send![sender, tag] };
            let Some(snapshot) = self.snapshot() else {
                return;
            };
            let today = snapshot.today.date;
            let shown = self.ivars().agenda_day.get().unwrap_or(today);
            let step = presenter::agenda_step(self.filter().get());
            let day = match direction {
                0 => None,
                n => shown
                    .checked_add_signed(Duration::days(step * n as i64))
                    .filter(|day| *day != today),
            };
            self.ivars().agenda_day.set(day);
            self.render();
        }

        #[unsafe(method(undoLast:))]
        fn undo_last(&self, _sender: Option<&AnyObject>) {
            match self.typing_undo() {
                Some(manager) => manager.undo(),
                None if self.can_undo_action() => {
                    self.send_visibly(Command::Undo);
                }
                None => {}
            }
        }

        /// Sent by the buttons of the card, whose tag is their position.
        #[unsafe(method(performCardButton:))]
        fn perform_card_button(&self, sender: &NSControl) {
            let button = self
                .screen()
                .and_then(|s| s.card.as_ref()?.buttons.get(sender.tag() as usize).copied());
            match button {
                Some(CardButton::UsePlan) => {
                    if let Some(snapshot) = self.snapshot() {
                        let today = &snapshot.today;
                        self.send_visibly(Command::PlanToday(
                            today.capacity,
                            today.mode,
                            today.hours,
                        ));
                    }
                }
                Some(CardButton::Adjust) => self.adjust(),
                Some(CardButton::Pause) => {
                    self.send_visibly(Command::PauseFocus);
                }
                Some(CardButton::Resume) => {
                    self.send_visibly(Command::ResumeFocus);
                }
                Some(CardButton::Finish) => {
                    self.send_visibly(Command::FinishFocus);
                }
                Some(CardButton::FinishDone(id)) => {
                    self.send_visibly(Command::FinishFocus);
                    self.send_visibly(Command::CompleteTask(id));
                }
                Some(CardButton::Task(action, id)) => self.run(action, RowId::Task(id)),
                None => {}
            }
        }

        #[unsafe(method(focusFreely:))]
        fn focus_freely(&self, _sender: Option<&AnyObject>) {
            self.send_visibly(Command::StartFocus(None, None));
        }

        #[unsafe(method(exportData:))]
        fn export_data(&self, _sender: Option<&AnyObject>) {
            if let Some(path) = system::ask_destination(&copy_name("json"), self.mtm()) {
                self.send_visibly(Command::Export(path));
            }
        }

        #[unsafe(method(backUp:))]
        fn back_up(&self, _sender: Option<&AnyObject>) {
            if let Some(path) = system::ask_destination(&copy_name("sqlite3"), self.mtm()) {
                self.send_visibly(Command::Backup(path));
            }
        }

        #[unsafe(method(restoreBackup:))]
        fn restore_backup(&self, _sender: Option<&AnyObject>) {
            let Some(path) = self.ask_backup() else {
                return;
            };
            // The first button is the one Return presses: it must be harmless.
            let buttons = [strings::CANCEL_RESTORE, strings::RESTORE];
            let answer = self.alert(strings::RESTORE_TITLE, strings::RESTORE_TEXT, &buttons);
            if answer == NSAlertSecondButtonReturn {
                self.save_draft();
                self.ivars().project.set(None);
                self.send_visibly(Command::Restore(path));
            }
        }

        #[unsafe(method(replaceDamaged:))]
        fn replace_damaged(&self, _sender: Option<&AnyObject>) {
            // Without a file it fails again, and offers the same options.
            self.open_storage(self.ask_backup());
        }

        #[unsafe(method(adjustPlan:))]
        fn adjust_plan(&self, _sender: Option<&AnyObject>) {
            self.adjust();
        }

        #[unsafe(method(refreshSheet:))]
        fn refresh_sheet(&self, _sender: Option<&AnyObject>) {
            if let Some(sheet) = self.sheet() {
                sheet.refresh();
            }
        }

        #[unsafe(method(saveSheet:))]
        fn save_sheet(&self, _sender: Option<&AnyObject>) {
            let Some(sheet) = self.sheet() else { return };
            match sheet.command() {
                Ok(command) => {
                    sheet.frame().show_saving();
                    self.ivars().submitted.set(true);
                    if !self.send(command) {
                        self.ivars().submitted.set(false);
                        sheet.frame().show_error(strings::WORKER_STOPPED);
                    }
                }
                Err(message) => sheet.frame().show_error(&message),
            }
        }

        #[unsafe(method(cancelSheet:))]
        fn cancel_sheet(&self, _sender: Option<&AnyObject>) {
            self.close_sheet();
        }
    }
);

impl Controller {
    /// Creates the only controller of the process.
    pub fn install(mtm: MainThreadMarker, data_dir: Option<PathBuf>) -> Retained<Self> {
        CONTROLLER.with(|cell| {
            cell.get_or_init(|| {
                let this = Self::alloc(mtm).set_ivars(Ivars {
                    data_dir,
                    ui: OnceCell::new(),
                    worker: RefCell::new(None),
                    snapshot: RefCell::new(None),
                    screen: RefCell::new(None),
                    section: Cell::new(Section::Today),
                    filters: Default::default(),
                    agenda_day: Cell::new(None),
                    project: Cell::new(None),
                    sheet: RefCell::new(None),
                    submitted: Cell::new(false),
                    capturing: RefCell::new(None),
                    stored_draft: RefCell::new(String::new()),
                    quitting: Cell::new(false),
                    notifications: OnceCell::new(),
                    notices: RefCell::default(),
                    new_notices: Cell::new(false),
                    refreshing: Cell::new(false),
                });
                // SAFETY: the signature of NSObject's `init` is correct.
                unsafe { msg_send![super(this), init] }
            })
            .clone()
        })
    }

    pub fn ui(&self) -> Option<&MainWindow> {
        self.ivars().ui.get()
    }

    pub fn sheet(&self) -> Option<Rc<Sheet>> {
        self.ivars().sheet.borrow().clone()
    }

    pub fn snapshot(&self) -> Option<Rc<Snapshot>> {
        self.ivars().snapshot.borrow().clone()
    }

    pub fn screen(&self) -> Option<Rc<Screen>> {
        self.ivars().screen.borrow().clone()
    }

    fn filter(&self) -> &Cell<usize> {
        &self.ivars().filters[self.ivars().section.get() as usize]
    }

    fn is_sidebar(&self, table: &NSTableView) -> bool {
        self.ui()
            .is_some_and(|ui| std::ptr::eq::<NSTableView>(&*ui.sidebar, table))
    }

    fn cell(&self, table: &NSTableView, row: usize) -> Option<Retained<NSView>> {
        if self.is_sidebar(table) {
            let section = *Section::ALL.get(row)?;
            let count = match (section, self.snapshot()) {
                (Section::Inbox, Some(snapshot)) => presenter::pending_count(&snapshot),
                _ => 0,
            };
            return Some(window::sidebar_cell(section, count, self.mtm()));
        }
        let screen = self.screen()?;
        Some(window::row_cell(screen.rows.get(row)?, self.mtm()))
    }

    // MARK: storage

    /// With a backup, it takes the place of a database that cannot be opened.
    fn open_storage(&self, backup: Option<PathBuf>) {
        let data_dir = self.ivars().data_dir.clone();
        let open = move || {
            let storage = |e: std::io::Error| RepositoryError::Storage(Box::new(e));
            let dir = match data_dir {
                Some(dir) => dir,
                None => system::default_data_dir().map_err(storage)?,
            };
            create_private_dir(&dir).map_err(storage)?;
            let database = dir.join(DATABASE);
            Ok(match backup {
                Some(backup) => SqliteRepository::open_restoring(&database, &backup, Utc::now())?,
                None => SqliteRepository::open(&database)?,
            })
        };
        let notify = |event| {
            DispatchQueue::main().exec_async(move || {
                CONTROLLER.with(|cell| {
                    if let Some(controller) = cell.get() {
                        controller.handle(event);
                    }
                });
            });
        };
        let clock = SystemClock {
            timezone: system::timezone,
        };
        match Worker::spawn(open, clock, notify) {
            Ok(worker) => {
                self.ivars().worker.replace(Some(worker));
            }
            Err(e) => self.open_failed(&RepositoryError::Storage(Box::new(e)).into()),
        }
    }

    /// Returns false if the worker is gone, in which case nothing will be saved.
    pub fn send(&self, command: Command) -> bool {
        let worker = self.ivars().worker.borrow();
        worker.as_ref().is_some_and(|w| w.send(command).is_ok())
    }

    fn send_visibly(&self, command: Command) -> bool {
        self.set_status(strings::SAVING, false);
        let sent = self.send(command);
        if !sent {
            self.set_status(strings::WORKER_STOPPED, true);
        }
        sent
    }

    fn handle(&self, event: Event) {
        match event {
            Event::Opened { draft, snapshot } => {
                if let Some(ui) = self.ui() {
                    // Something may have been typed while the storage was opening.
                    let typed = ui.capture.stringValue().to_string();
                    if typed.is_empty() {
                        ui.capture.setStringValue(&NSString::from_str(&draft));
                    }
                }
                self.ivars().stored_draft.replace(draft);
                self.show_snapshot(snapshot);
                // Makes the backup of the day, with the window already usable.
                self.send(Command::Refresh);
            }
            Event::OpenFailed(error) => self.open_failed(&error),
            Event::Finished {
                command,
                result,
                snapshot,
            } => {
                let read_error = match snapshot {
                    Ok(snapshot) => {
                        if command == Command::Refresh {
                            self.refreshed(snapshot);
                        } else {
                            self.show_snapshot(snapshot);
                        }
                        None
                    }
                    Err(error) => Some(error),
                };
                self.finished(command, result);
                if let Some(error) = read_error {
                    self.set_status(&strings::error(&error), true);
                }
            }
        }
    }

    /// The clock moved on. Only draws if something changed with it, so that
    /// nobody loses their place in the list every minute.
    fn refreshed(&self, snapshot: Snapshot) {
        let same = self.snapshot().is_some_and(|old| {
            let old = Snapshot {
                now: snapshot.now,
                ..(*old).clone()
            };
            old == snapshot
        });
        if same {
            self.ivars().snapshot.replace(Some(Rc::new(snapshot)));
            // Time alone can also change which ones are left.
            self.sync_reminders();
        } else {
            self.show_snapshot(snapshot);
        }
    }

    fn finished(&self, command: Command, result: Result<(), AppError>) {
        let new_notices = self.ivars().new_notices.replace(false);
        if result.is_ok() && matches!(command, Command::StartFocus(..)) {
            self.select_section(Section::Today);
        }
        match command {
            // Nobody asked for it, so it is only mentioned if it fails.
            Command::Refresh => {
                if let Err(error) = result {
                    self.set_status(&strings::error(&error), true);
                }
            }
            Command::SaveDraft(text) => self.draft_saved(text, result),
            Command::Capture(text) => self.capture_finished(&text, result),
            _ if self.ivars().submitted.replace(false) => match (result, self.sheet()) {
                (Ok(()), _) => {
                    self.close_sheet();
                    self.set_status(strings::SAVED, false);
                    // The question of the system only makes sense here, when
                    // the user has just asked for a reminder.
                    if new_notices && self.notifications().permission() == Permission::NotAsked {
                        self.notifications().ask_permission();
                    }
                }
                (Err(error), Some(sheet)) => {
                    sheet.frame().show_error(&strings::not_saved(&error));
                }
                (Err(error), None) => self.set_status(&strings::not_saved(&error), true),
            },
            Command::FinishFocus if result.is_ok() => {
                self.set_status(strings::FOCUS_ENDED, false);
            }
            Command::FinishReview if result.is_ok() => {
                self.set_status(strings::REVIEW_SAVED, false);
            }
            Command::Export(_) => match result {
                Ok(()) => self.set_status(strings::EXPORTED, false),
                Err(error) => self.set_status(&strings::not_copied(&error), true),
            },
            Command::Backup(_) => match result {
                Ok(()) => self.set_status(strings::BACKED_UP, false),
                Err(error) => self.set_status(&strings::not_copied(&error), true),
            },
            Command::Restore(_) => match result {
                Ok(()) => self.set_status(strings::RESTORED, false),
                Err(error) => self.set_status(&strings::not_restored(&error), true),
            },
            Command::Undo => match result {
                Ok(()) => self.set_status(strings::UNDONE, false),
                Err(error) => self.set_status(&strings::error(&error), true),
            },
            _ => match result {
                Ok(()) => self.set_status(strings::SAVED, false),
                Err(error) => self.set_status(&strings::not_saved(&error), true),
            },
        }
    }

    // MARK: reminders

    pub fn notifications(&self) -> &Notifications {
        // Another profile must not replace the reminders of the real one, which
        // share the identifier of the app. The smoke test has its own.
        let enabled = self.ivars().data_dir.is_none() || cfg!(feature = "smoke");
        self.ivars()
            .notifications
            .get_or_init(|| Notifications::new(enabled))
    }

    fn sync_reminders(&self) {
        let Some(snapshot) = self.snapshot() else {
            return;
        };
        let notices = presenter::notices(&snapshot, &SystemDates::new());
        let before = self.ivars().notices.replace(notices.clone());
        if notices.iter().any(|notice| !before.contains(notice)) {
            self.ivars().new_notices.set(true);
        }
        self.notifications().sync(notices, snapshot.now);
    }

    /// Why the reminders asked for will not arrive, if that is so.
    fn reminder_notice(&self) -> Option<&'static str> {
        if self.ivars().notices.borrow().is_empty() {
            return None;
        }
        match self.notifications().permission() {
            Permission::Unavailable => Some(strings::REMINDERS_UNAVAILABLE),
            Permission::NotAsked => Some(strings::REMINDERS_NOT_ASKED),
            Permission::Denied => Some(strings::REMINDERS_DENIED),
            Permission::Unknown | Permission::Allowed => None,
        }
    }

    pub fn read_permission(&self) {
        self.notifications().read_permission();
    }

    pub fn permission_read(&self, permission: Permission) {
        if self.notifications().permission() != permission {
            self.notifications().set_permission(permission);
            self.sync_reminders();
            self.render();
        }
    }

    pub fn pending_read(&self, keys: Vec<String>) {
        self.notifications().remove_stale(keys);
    }

    pub fn reminder_failed(&self) {
        self.set_status(strings::REMINDER_FAILED, true);
    }

    /// The user opened a reminder.
    pub fn open_today(&self) {
        if let Some(ui) = self.ui() {
            ui.window.makeKeyAndOrderFront(None);
            self.select_section(Section::Today);
        }
    }

    /// The panel starts in the folder of the automatic backups, which is hard
    /// to find by hand.
    fn ask_backup(&self) -> Option<PathBuf> {
        let dir = self.ivars().data_dir.clone();
        let dir = dir.or_else(|| system::default_data_dir().ok());
        system::ask_file(dir.map(|dir| dir.join("Backups")).as_deref(), self.mtm())
    }

    fn open_failed(&self, error: &AppError) {
        let damaged = matches!(error, AppError::Repository(RepositoryError::Corrupt(_)));
        let mut buttons = vec![strings::RETRY, strings::QUIT];
        if damaged {
            buttons.insert(1, strings::MENU_RESTORE);
        }
        let answer = self.alert(strings::OPEN_FAILED, &strings::error(error), &buttons);
        if answer == NSAlertFirstButtonReturn {
            self.open_storage(None);
        } else if damaged && answer == NSAlertSecondButtonReturn {
            // From the event loop: this runs in a block of the main queue, which
            // is blocked meanwhile, and the panel may need it.
            // SAFETY: `replaceDamaged:` takes one nullable object argument.
            let () = unsafe {
                msg_send![
                    self,
                    performSelector: sel!(replaceDamaged:),
                    withObject: None::<&AnyObject>,
                    afterDelay: 0.0f64
                ]
            };
        } else {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }

    // MARK: capture

    fn capture(&self) {
        let Some(ui) = self.ui() else { return };
        let text = ui.capture.stringValue().to_string();
        let busy = self.ivars().capturing.borrow().is_some();
        if text.trim().is_empty() || busy || self.snapshot().is_none() {
            return;
        }
        if self.send_visibly(Command::Capture(text.clone())) {
            self.ivars().capturing.replace(Some(text));
        }
    }

    /// The field is only cleared here, once the text is committed.
    fn capture_finished(&self, text: &str, result: Result<(), AppError>) {
        self.ivars().capturing.replace(None);
        let Some(ui) = self.ui() else { return };
        match result {
            Ok(()) => {
                let current = ui.capture.stringValue().to_string();
                let rest = presenter::remaining_draft(&current, text);
                ui.capture.setStringValue(&NSString::from_str(&rest));
                if let Some(manager) = ui.capture.currentEditor().and_then(|e| e.undoManager()) {
                    // ⌘Z must not bring back text that is already in the inbox.
                    manager.removeAllActions();
                }
                self.save_draft();
                self.set_status(strings::CAPTURED, false);
            }
            Err(error) => self.set_status(&strings::not_saved(&error), true),
        }
    }

    fn draft_command(&self) -> Command {
        let text = self.ui().map(|ui| ui.capture.stringValue().to_string());
        Command::SaveDraft(text.unwrap_or_default())
    }

    fn save_draft(&self) {
        let ready = self.snapshot().is_some() && self.ivars().capturing.borrow().is_none();
        let command = self.draft_command();
        let changed = !matches!(&command, Command::SaveDraft(text)
            if *text == *self.ivars().stored_draft.borrow());
        if ready && changed {
            self.send(command);
        }
    }

    fn draft_saved(&self, text: String, result: Result<(), AppError>) {
        let quitting = self.ivars().quitting.replace(false);
        let app = NSApplication::sharedApplication(self.mtm());
        match result {
            Ok(()) => {
                if !text.is_empty() {
                    self.set_status(strings::DRAFT_KEPT, false);
                }
                self.ivars().stored_draft.replace(text);
                if quitting {
                    app.replyToApplicationShouldTerminate(true);
                }
            }
            Err(error) if quitting => {
                let quit = text.is_empty()
                    || self.alert(
                        strings::DRAFT_LOST_TITLE,
                        &format!(
                            "{}\n\n{}",
                            strings::error(&error),
                            strings::draft_lost(&text)
                        ),
                        &[strings::KEEP_OPEN, strings::QUIT_ANYWAY],
                    ) != NSAlertFirstButtonReturn;
                app.replyToApplicationShouldTerminate(quit);
            }
            Err(error) => self.set_status(&strings::not_saved(&error), true),
        }
    }

    // MARK: rows and editor

    fn selected(&self) -> Option<RowId> {
        self.row_id(self.ui()?.list.selectedRow())
    }

    /// `None` for headings and for the -1 that AppKit uses as "no row".
    fn row_id(&self, row: NSInteger) -> Option<RowId> {
        let row = usize::try_from(row).ok()?;
        self.screen()?.rows.get(row)?.id
    }

    /// Actions of the selected row.
    fn actions(&self) -> &'static [Action] {
        let row = || {
            let row = usize::try_from(self.ui()?.list.selectedRow()).ok()?;
            Some(self.screen()?.rows.get(row)?.actions)
        };
        row().unwrap_or_default()
    }

    /// The row an action applies to: the selected one or, to start or to be
    /// helped to, also the next action.
    fn target(&self, action: Action) -> Option<RowId> {
        if self.actions().contains(&action) {
            return self.selected();
        }
        let screen = self.screen()?;
        let buttons = &screen.card.as_ref()?.buttons;
        buttons.iter().find_map(|button| match button {
            CardButton::Task(Action::Stuck, id) if action == Action::Stuck => {
                Some(RowId::Task(*id))
            }
            CardButton::Task(Action::Postpone, id) if action == Action::PostponeUntil => {
                Some(RowId::Task(*id))
            }
            CardButton::Task(Action::Start, id)
                if matches!(action, Action::Start | Action::StartTimed) =>
            {
                Some(RowId::Task(*id))
            }
            _ => None,
        })
    }

    fn perform(&self, action: Action) {
        if let Some(row) = self.target(action) {
            self.run(action, row);
        }
    }

    fn adjust(&self) {
        if let Some(snapshot) = self.snapshot() {
            let sheet = Adjust::new(&snapshot.today, self, self.mtm());
            self.present(Sheet::Adjust(sheet));
        }
    }

    /// Time proposed for something new: the next half hour, or the morning of
    /// the date shown in the agenda.
    fn new_span(&self, duration: Duration) -> Option<TimeSpan> {
        let snapshot = self.snapshot()?;
        let shown = self.ivars().agenda_day.get();
        let shown = shown.filter(|_| self.ivars().section.get() == Section::Agenda);
        let start = match shown {
            Some(day) => {
                let morning = NaiveTime::from_hms_opt(9, 0, 0)?;
                local_instant(day, morning, snapshot.today.timezone)
            }
            None => next_half_hour(chrono::Utc::now()),
        };
        TimeSpan::new(start, start + duration).ok()
    }

    fn run(&self, action: Action, row: RowId) {
        let Some(snapshot) = self.snapshot() else {
            return;
        };
        if self.sheet().is_some() {
            return;
        }
        // What is done to one of the times is done to the appointment, but skipping.
        let row = match (action, row) {
            (Action::Skip, RowId::EventOn(id, date)) => {
                self.send_visibly(Command::SkipEventDate(id, date));
                return;
            }
            (_, RowId::EventOn(id, _)) => RowId::Event(id),
            (_, row) => row,
        };
        let today = &snapshot.today;
        let tomorrow = LocalDay {
            // Only fails at the end of the calendar, 260 millennia from now.
            date: today.date.succ_opt().unwrap_or(today.date),
            timezone: today.timezone,
        };
        let command = match (action, row) {
            (Action::Convert, RowId::Item(id)) => {
                if let Some(item) = snapshot.inbox.iter().find(|item| item.id == id) {
                    self.present(Sheet::Task(Editor::convert(
                        item,
                        &snapshot.projects,
                        self,
                        self.mtm(),
                    )));
                }
                return;
            }
            (Action::ConvertEvent, RowId::Item(id)) => {
                let item = snapshot.inbox.iter().find(|item| item.id == id);
                if let (Some(item), Some(span)) = (item, self.new_span(Duration::hours(1))) {
                    let editor = EventEditor::convert(item, span, self, self.mtm());
                    self.present(Sheet::Event(editor));
                }
                return;
            }
            (Action::Schedule, RowId::Task(id)) => {
                let task = snapshot.tasks.iter().find(|task| task.id == id);
                let (minutes, slot) = presenter::block_proposal(&snapshot, id);
                let span = slot.or_else(|| self.new_span(Duration::minutes(minutes.into())));
                if let (Some(task), Some(span)) = (task, span) {
                    let editor = EventEditor::reserve(task, span, self, self.mtm());
                    self.present(Sheet::Event(editor));
                }
                return;
            }
            (Action::Edit, RowId::Event(id)) => {
                if let Some(event) = snapshot.events.iter().find(|event| event.id == id) {
                    let editor = EventEditor::edit(event, self, self.mtm());
                    self.present(Sheet::Event(editor));
                }
                return;
            }
            (Action::Edit, RowId::Note(id)) => {
                if let Some(note) = snapshot.notes.iter().find(|note| note.id == id) {
                    let projects = &snapshot.projects;
                    let editor = NoteEditor::new(Some(note), None, projects, self, self.mtm());
                    self.present(Sheet::Note(editor));
                }
                return;
            }
            (Action::Edit, RowId::Project(id)) => {
                if let Some(project) = snapshot.projects.iter().find(|p| p.id == id) {
                    let editor = ProjectEditor::new(Some(project), self, self.mtm());
                    self.present(Sheet::Project(editor));
                }
                return;
            }
            (Action::Open, RowId::Project(id)) => {
                // The review also lists projects. Changing section closes the open one.
                self.select_section(Section::Projects);
                self.ivars().project.set(Some(id));
                return self.render();
            }
            (Action::Complete, RowId::Project(id)) => {
                Command::SetProjectState(id, ProjectState::Completed)
            }
            (Action::Reopen, RowId::Project(id)) => {
                Command::SetProjectState(id, ProjectState::Active)
            }
            (Action::Edit, RowId::Routine(id)) => {
                if let Some(routine) = snapshot.routines.iter().find(|r| r.id == id) {
                    let editor = RoutineEditor::new(Some(routine), self, self.mtm());
                    self.present(Sheet::Routine(editor));
                }
                return;
            }
            (Action::Complete, RowId::Routine(id)) => {
                Command::MarkRoutine(id, today.date, Some(RoutineMark::Done))
            }
            (Action::Skip, RowId::Routine(id)) => {
                Command::MarkRoutine(id, today.date, Some(RoutineMark::Skipped))
            }
            (Action::Reopen, RowId::Routine(id)) => Command::MarkRoutine(id, today.date, None),
            (Action::Archive | Action::Unarchive, RowId::Routine(id)) => {
                archive_command(action, RecordId::Routine(id))
            }
            (Action::ConvertNote, RowId::Item(id)) => Command::ConvertToNote(id),
            (Action::Edit, RowId::Task(id)) => {
                if let Some(task) = snapshot.tasks.iter().find(|task| task.id == id) {
                    let editor = Editor::edit(task, &snapshot.projects, self, self.mtm());
                    self.present(Sheet::Task(editor));
                }
                return;
            }
            (Action::Stuck, RowId::Task(id)) => {
                if let Some(task) = snapshot.tasks.iter().find(|task| task.id == id) {
                    let sheet = Stuck::new(task, tomorrow, self, self.mtm());
                    self.present(Sheet::Stuck(sheet));
                }
                return;
            }
            (Action::Start, RowId::Task(id)) => Command::StartFocus(Some(id), None),
            (Action::StartTimed, RowId::Task(id)) => {
                if let Some(task) = snapshot.tasks.iter().find(|task| task.id == id) {
                    let editor = FocusEditor::new(task, self, self.mtm());
                    self.present(Sheet::Focus(editor));
                }
                return;
            }
            (Action::Postpone, RowId::Task(id)) => Command::PostponeTask(id, tomorrow),
            (Action::PostponeUntil, RowId::Task(id)) => {
                if let Some(task) = snapshot.tasks.iter().find(|task| task.id == id) {
                    let editor = PostponeEditor::new(task, tomorrow, self, self.mtm());
                    self.present(Sheet::Postpone(editor));
                }
                return;
            }
            (Action::AddToday, RowId::Task(id)) => Command::AddToToday(id),
            (Action::RemoveToday, RowId::Task(id)) => Command::RemoveFromToday(id),
            (Action::MoveUp, RowId::Task(id)) => Command::MoveUpToday(id),
            (Action::Complete, RowId::Task(id)) => Command::CompleteTask(id),
            (Action::Reopen, RowId::Task(id)) => Command::ReopenTask(id),
            (Action::Archive, RowId::Task(id)) => Command::ArchiveTask(id),
            (Action::Unarchive, RowId::Task(id)) => Command::UnarchiveTask(id),
            (Action::Archive, RowId::Item(id)) => Command::ArchiveItem(id),
            (Action::Unarchive, RowId::Item(id)) => Command::UnarchiveItem(id),
            (Action::Archive | Action::Unarchive, RowId::Event(id)) => {
                archive_command(action, RecordId::Event(id))
            }
            (Action::Archive | Action::Unarchive, RowId::Note(id)) => {
                archive_command(action, RecordId::Note(id))
            }
            (Action::Archive | Action::Unarchive, RowId::Project(id)) => {
                archive_command(action, RecordId::Project(id))
            }
            // No row offers any other combination.
            _ => return,
        };
        self.send_visibly(command);
    }

    /// Opens the form for what `section` is about.
    fn create_in(&self, section: Section) {
        let Some(snapshot) = self.snapshot() else {
            return;
        };
        let projects = &snapshot.projects;
        let project = self.ivars().project.get();
        let mtm = self.mtm();
        self.present(match section {
            Section::Agenda => match self.new_span(Duration::hours(1)) {
                Some(span) => Sheet::Event(EventEditor::create(span, self, mtm)),
                None => return,
            },
            Section::Notes => Sheet::Note(NoteEditor::new(None, project, projects, self, mtm)),
            Section::Projects => Sheet::Project(ProjectEditor::new(None, self, mtm)),
            Section::Review => {
                self.send_visibly(Command::FinishReview);
                return;
            }
            Section::Routines => Sheet::Routine(RoutineEditor::new(None, self, mtm)),
            Section::Today | Section::Inbox | Section::Tasks | Section::Search => {
                Sheet::Task(Editor::create(project, projects, self, mtm))
            }
        });
    }

    /// Selects the row, as Finder does, so that the menu acts on it.
    pub fn show_row_menu(&self, menu: &NSMenu, row: NSInteger) {
        let Some(ui) = self.ui() else { return };
        let actions = match usize::try_from(row) {
            Ok(index) if self.row_id(row).is_some() => {
                let index = NSIndexSet::indexSetWithIndex(index);
                ui.list.selectRowIndexes_byExtendingSelection(&index, false);
                self.actions()
            }
            _ => Default::default(),
        };
        menu::fill_row_menu(menu, actions, self, self.mtm());
    }

    fn present(&self, sheet: Sheet) {
        let Some(ui) = self.ui() else { return };
        if self.sheet().is_some() || self.snapshot().is_none() {
            return;
        }
        let sheet = Rc::new(sheet);
        self.ivars().submitted.set(false);
        self.ivars().sheet.replace(Some(sheet.clone()));
        let ended = RcBlock::new(|_: NSModalResponse| {});
        ui.window
            .beginSheet_completionHandler(&sheet.frame().window, Some(&ended));
    }

    fn close_sheet(&self) {
        let sheet = self.ivars().sheet.take();
        if let (Some(sheet), Some(ui)) = (sheet, self.ui()) {
            ui.window.endSheet(&sheet.frame().window);
            sheet.frame().window.orderOut(None);
        }
    }

    // MARK: undo

    /// Undo manager of the text being edited, if there is some typing to undo.
    fn typing_undo(&self) -> Option<Retained<NSUndoManager>> {
        let app = NSApplication::sharedApplication(self.mtm());
        let responder = app.keyWindow()?.firstResponder()?;
        let manager = responder.downcast::<NSText>().ok()?.undoManager()?;
        manager.canUndo().then_some(manager)
    }

    fn can_undo_action(&self) -> bool {
        self.sheet().is_none() && self.snapshot().is_some_and(|s| s.undo.is_some())
    }

    fn validate(&self, item: &NSMenuItem) -> bool {
        let Some(action) = item.action() else {
            return false;
        };
        let free = self.sheet().is_none() && self.snapshot().is_some();
        if action == sel!(undoLast:) {
            let typing = self.typing_undo().is_some();
            let kind = self.snapshot().and_then(|s| s.undo);
            let title = match kind {
                _ if typing => strings::MENU_UNDO_TYPING.to_owned(),
                Some(kind) => strings::undo(kind),
                None => strings::MENU_UNDO.to_owned(),
            };
            item.setTitle(&NSString::from_str(&title));
            typing || self.can_undo_action()
        } else if action == sel!(performRowAction:) {
            let row_action = usize::try_from(item.tag())
                .ok()
                .and_then(|i| Action::ALL.get(i));
            free && row_action.is_some_and(|a| self.target(*a).is_some())
        } else if action == sel!(reminderSettings:) {
            self.notifications().permission() != Permission::Unavailable
        } else if action == sel!(moveAgenda:) {
            free && self.agenda_moves()
        } else {
            free
        }
    }

    /// The screen shows dates one can move through.
    fn agenda_moves(&self) -> bool {
        self.ivars().section.get() == Section::Agenda
            && presenter::agenda_step(self.filter().get()) > 0
    }

    // MARK: rendering

    fn show_snapshot(&self, snapshot: Snapshot) {
        self.ivars().snapshot.replace(Some(Rc::new(snapshot)));
        // Before drawing, which says whether they will arrive.
        self.sync_reminders();
        self.render();
    }

    fn select_section(&self, section: Section) {
        if let Some(ui) = self.ui() {
            // Notifies the delegate, which renders the section.
            let index = NSIndexSet::indexSetWithIndex(section as usize);
            ui.sidebar
                .selectRowIndexes_byExtendingSelection(&index, false);
        }
    }

    fn render(&self) {
        let Some(ui) = self.ui() else { return };
        let section = self.ivars().section.get();
        let filter = self.filter().get();
        let selected = self.selected();
        let previous_row = ui.list.selectedRow();

        let query = ui.search.stringValue().to_string();
        let screen = self.snapshot().map(|snapshot| {
            let view = View {
                section,
                filter,
                day: self.ivars().agenda_day.get(),
                project: self.ivars().project.get(),
                notice: self.reminder_notice(),
                query: &query,
            };
            Rc::new(presenter::screen(&snapshot, view, &SystemDates::new()))
        });
        self.ivars().screen.replace(screen.clone());

        let heading = screen.as_ref().and_then(|s| s.heading.as_deref());
        let title = NSString::from_str(heading.unwrap_or(section.title()));
        ui.heading.setStringValue(&title);
        ui.list.setAccessibilityLabel(Some(&title));
        let filters = section.filters();
        let inside = self.ivars().project.get().is_some();
        ui.back.setHidden(!inside);
        ui.filter.setHidden(filters.is_empty() || inside);
        ui.search.setHidden(section != Section::Search);
        ui.filter.setSegmentCount(filters.len() as NSInteger);
        for (index, text) in filters.iter().enumerate() {
            ui.filter
                .setLabel_forSegment(&NSString::from_str(text), index as NSInteger);
        }
        if !filters.is_empty() {
            ui.filter.setSelectedSegment(filter as NSInteger);
        }
        let (caption, empty) = match &screen {
            // A card already says why the list is empty.
            Some(screen) if screen.rows.is_empty() && screen.card.is_none() => {
                (screen.caption.as_str(), screen.empty)
            }
            Some(screen) => (screen.caption.as_str(), ""),
            None => ("", strings::LOADING),
        };
        ui.caption.setStringValue(&NSString::from_str(caption));
        ui.caption.setHidden(caption.is_empty());
        self.render_card(ui, screen.as_deref());
        ui.empty.setStringValue(&NSString::from_str(empty));
        ui.empty.setHidden(empty.is_empty());

        self.ivars().refreshing.set(true);
        ui.list.reloadData();
        let rows = screen.as_deref().map_or(&[][..], |s| &s.rows);
        let position = selected.and_then(|id| rows.iter().position(|row| row.id == Some(id)));
        // If the selected row left the list, its neighbour takes its place.
        let fallback = || {
            let row = usize::try_from(previous_row).ok()?;
            selected
                .and(rows.len().checked_sub(1))
                .map(|last| row.min(last))
                .filter(|row| rows[*row].id.is_some())
        };
        match position.or_else(fallback) {
            Some(row) => {
                let index = NSIndexSet::indexSetWithIndex(row);
                ui.list.selectRowIndexes_byExtendingSelection(&index, false);
            }
            // SAFETY: a nil sender is valid for this action.
            None => unsafe { ui.list.deselectAll(None) },
        }
        ui.sidebar.reloadDataForRowIndexes_columnIndexes(
            &NSIndexSet::indexSetWithIndex(Section::Inbox as usize),
            &NSIndexSet::indexSetWithIndex(0),
        );
        self.ivars().refreshing.set(false);

        let ready = screen.is_some();
        ui.capture_button.setEnabled(ready);
        ui.create.setEnabled(ready);
        let create = match section {
            Section::Agenda => strings::NEW_EVENT,
            Section::Notes => strings::NEW_NOTE,
            Section::Projects if !inside => strings::NEW_PROJECT,
            Section::Routines => strings::NEW_ROUTINE,
            Section::Review => strings::FINISH_REVIEW,
            _ => strings::NEW_TASK,
        };
        ui.create.setTitle(&NSString::from_str(create));
        for button in &ui.agenda {
            button.setHidden(!self.agenda_moves());
            button.setEnabled(ready);
        }
        self.render_actions();
        let undo = self.snapshot().and_then(|s| s.undo);
        ui.undo.setHidden(undo.is_none());
        if let Some(kind) = undo {
            ui.undo.setTitle(&NSString::from_str(&strings::undo(kind)));
        }
    }

    fn render_card(&self, ui: &MainWindow, screen: Option<&Screen>) {
        let card = screen.and_then(|screen| screen.card.as_ref());
        ui.card.view.setHidden(card.is_none());
        let Some(card) = card else { return };
        let set = |field: &NSTextField, text: &str| {
            field.setStringValue(&NSString::from_str(text));
            field.setHidden(text.is_empty());
        };
        set(&ui.card.label, card.label);
        set(&ui.card.title, &card.title);
        set(&ui.card.text, &card.text);
        for (index, view) in ui.card.buttons.iter().enumerate() {
            let button = card.buttons.get(index);
            view.setHidden(button.is_none());
            if let Some(button) = button {
                view.setTitle(&NSString::from_str(button.title()));
            }
        }
    }

    /// Buttons of the selected row, or those of the first one, disabled.
    fn render_actions(&self) {
        let Some(ui) = self.ui() else { return };
        let enabled = self.selected().is_some();
        let first = || {
            let screen = self.screen()?;
            let row = screen.rows.iter().find(|row| row.id.is_some())?;
            Some(row.actions)
        };
        let actions = if enabled {
            self.actions()
        } else {
            first().unwrap_or_default()
        };
        for (index, button) in ui.actions.iter().enumerate() {
            let action = actions.get(index);
            button.setHidden(action.is_none());
            if let Some(action) = action {
                button.setTitle(&NSString::from_str(action.title()));
                button.setTag(*action as NSInteger);
            }
            button.setEnabled(enabled);
        }
    }

    fn set_status(&self, text: &str, is_error: bool) {
        let Some(ui) = self.ui() else { return };
        // The result comes right after "Saving": saying both would only delay it.
        if text != strings::SAVING {
            system::announce(text, is_error, &ui.window);
        }
        let text = NSString::from_str(text);
        ui.status.setStringValue(&text);
        ui.status.setToolTip(Some(&text));
        let color = if is_error {
            NSColor::systemRedColor()
        } else {
            NSColor::secondaryLabelColor()
        };
        ui.status.setTextColor(Some(&color));
    }

    fn alert(&self, title: &str, text: &str, buttons: &[&str]) -> NSModalResponse {
        let alert = NSAlert::new(self.mtm());
        alert.setAlertStyle(NSAlertStyle::Warning);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(text));
        for button in buttons {
            alert.addButtonWithTitle(&NSString::from_str(button));
        }
        alert.runModal()
    }
}

fn archive_command(action: Action, id: RecordId) -> Command {
    if action == Action::Unarchive {
        Command::UnarchiveRecord(id)
    } else {
        Command::ArchiveRecord(id)
    }
}

/// Start of the next half hour, which is where new events begin.
fn next_half_hour(now: Timestamp) -> Timestamp {
    const HALF_HOUR: i64 = 30 * 60;
    let past = now.timestamp().rem_euclid(HALF_HOUR);
    Timestamp::from_timestamp(now.timestamp() - past + HALF_HOUR, 0).unwrap_or(now)
}

/// Proposed name of a copy, with the date.
fn copy_name(extension: &str) -> String {
    let today = Utc::now().with_timezone(&system::timezone()).date_naive();
    format!("Ritmo {today}.{extension}")
}

fn schedule_tick() {
    let when = DispatchTime::try_from(CLOCK_TICK).unwrap_or(DispatchTime::NOW);
    // It only fails for times that cannot be represented.
    let _ = DispatchQueue::main().after(when, || {
        CONTROLLER.with(|cell| {
            let controller = cell.get();
            if let Some(controller) = controller.filter(|c| c.snapshot().is_some()) {
                controller.send(Command::Refresh);
            }
        });
        schedule_tick();
    });
}

/// The folder holds personal data: only its owner can enter.
fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}

/// Runs `work` with the controller. Only for code already on the main thread.
pub fn with_controller<T>(work: impl FnOnce(&Controller) -> T) -> Option<T> {
    CONTROLLER.with(|cell| cell.get().map(|controller| work(controller)))
}
