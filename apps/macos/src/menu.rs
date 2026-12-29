//! Native menu bar.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::NSString;

use crate::presenter::{Action, Section};
use crate::strings;

struct Builder<'a> {
    mtm: MainThreadMarker,
    bar: &'a NSMenu,
}

impl Builder<'_> {
    fn menu(&self, title: &str) -> Retained<NSMenu> {
        let title = NSString::from_str(title);
        let menu = NSMenu::initWithTitle(NSMenu::alloc(self.mtm), &title);
        let holder = NSMenuItem::new(self.mtm);
        holder.setTitle(&title);
        holder.setSubmenu(Some(&menu));
        self.bar.addItem(&holder);
        menu
    }

    /// Without a target the action travels the responder chain.
    fn item(
        &self,
        menu: &NSMenu,
        title: &str,
        action: Sel,
        key: &str,
        target: Option<&AnyObject>,
    ) -> Retained<NSMenuItem> {
        // SAFETY: every selector passed here takes one object argument, as
        // menu actions require.
        let item = unsafe {
            menu.addItemWithTitle_action_keyEquivalent(
                &NSString::from_str(title),
                Some(action),
                &NSString::from_str(key),
            )
        };
        // SAFETY: the only target used is the controller, which lives as long
        // as the process.
        unsafe { item.setTarget(target) };
        item
    }

    fn separator(&self, menu: &NSMenu) {
        menu.addItem(&NSMenuItem::separatorItem(self.mtm));
    }
}

/// Menu of a row, with only what can be done with it.
pub fn fill_row_menu(menu: &NSMenu, actions: &[Action], target: &AnyObject, mtm: MainThreadMarker) {
    menu.removeAllItems();
    let b = Builder { mtm, bar: menu };
    for (tag, action) in Action::ALL.into_iter().enumerate() {
        if actions.contains(&action) {
            b.item(
                menu,
                action.title(),
                sel!(performRowAction:),
                "",
                Some(target),
            )
            .setTag(tag as isize);
        }
    }
}

pub fn install(app: &NSApplication, target: &AnyObject, mtm: MainThreadMarker) {
    let bar = NSMenu::new(mtm);
    let b = Builder { mtm, bar: &bar };
    let own = Some(target);
    let command = NSEventModifierFlags::Command;

    let menu = b.menu(strings::APP_NAME);
    let about = sel!(orderFrontStandardAboutPanel:);
    b.item(&menu, strings::MENU_ABOUT, about, "", None);
    b.separator(&menu);
    let reminders = sel!(reminderSettings:);
    b.item(&menu, strings::MENU_REMINDERS, reminders, "", own);
    b.separator(&menu);
    b.item(&menu, strings::MENU_HIDE, sel!(hide:), "h", None);
    let others = sel!(hideOtherApplications:);
    b.item(&menu, strings::MENU_HIDE_OTHERS, others, "h", None)
        .setKeyEquivalentModifierMask(command | NSEventModifierFlags::Option);
    let show_all = sel!(unhideAllApplications:);
    b.item(&menu, strings::MENU_SHOW_ALL, show_all, "", None);
    b.separator(&menu);
    b.item(&menu, strings::MENU_QUIT, sel!(terminate:), "q", None);

    let menu = b.menu(strings::MENU_FILE);
    b.item(&menu, strings::MENU_CAPTURE, sel!(focusCapture:), "n", own);
    b.item(&menu, strings::NEW_TASK, sel!(newTask:), "N", own);
    b.item(&menu, strings::NEW_EVENT, sel!(newEvent:), "n", own)
        .setKeyEquivalentModifierMask(command | NSEventModifierFlags::Option);
    b.item(&menu, strings::NEW_NOTE, sel!(newNote:), "n", own)
        .setKeyEquivalentModifierMask(command | NSEventModifierFlags::Control);
    b.item(&menu, strings::NEW_PROJECT, sel!(newProject:), "", own);
    b.item(&menu, strings::NEW_ROUTINE, sel!(newRoutine:), "", own);
    b.separator(&menu);
    b.item(&menu, strings::MENU_EXPORT, sel!(exportData:), "", own);
    b.item(&menu, strings::MENU_BACKUP, sel!(backUp:), "", own);
    b.item(&menu, strings::MENU_RESTORE, sel!(restoreBackup:), "", own);
    b.separator(&menu);
    b.item(&menu, strings::MENU_CLOSE, sel!(performClose:), "w", None);

    let menu = b.menu(strings::MENU_EDIT);
    b.item(&menu, strings::MENU_UNDO, sel!(undoLast:), "z", own);
    b.item(&menu, strings::MENU_REDO, sel!(redo:), "Z", None);
    b.separator(&menu);
    b.item(&menu, strings::MENU_CUT, sel!(cut:), "x", None);
    b.item(&menu, strings::MENU_COPY, sel!(copy:), "c", None);
    b.item(&menu, strings::MENU_PASTE, sel!(paste:), "v", None);
    let select_all = sel!(selectAll:);
    b.item(&menu, strings::MENU_SELECT_ALL, select_all, "a", None);
    b.separator(&menu);
    b.item(&menu, strings::MENU_FIND, sel!(find:), "f", own);

    let menu = b.menu(strings::MENU_ITEM);
    for (tag, action) in Action::ALL.into_iter().enumerate() {
        let (key, extra) = match action {
            Action::Convert => ("t", NSEventModifierFlags::empty()),
            Action::ConvertEvent => ("T", NSEventModifierFlags::Shift),
            Action::ConvertNote => (
                "T",
                NSEventModifierFlags::Shift | NSEventModifierFlags::Control,
            ),
            Action::Start => ("l", NSEventModifierFlags::empty()),
            Action::StartTimed => ("l", NSEventModifierFlags::Option),
            Action::Skip => ("s", NSEventModifierFlags::Control),
            Action::Open => ("o", NSEventModifierFlags::empty()),
            Action::Schedule => ("b", NSEventModifierFlags::empty()),
            Action::Complete => ("d", NSEventModifierFlags::empty()),
            Action::Reopen => ("r", NSEventModifierFlags::empty()),
            Action::Edit => ("e", NSEventModifierFlags::empty()),
            // Not ⌘⌫: that one deletes text in the capture field.
            Action::Archive => ("a", NSEventModifierFlags::Control),
            Action::Unarchive => ("r", NSEventModifierFlags::Control),
            Action::AddToday => ("t", NSEventModifierFlags::Control),
            Action::RemoveToday => ("d", NSEventModifierFlags::Control),
            // Up arrow, as AppKit names it in key equivalents.
            Action::MoveUp => ("\u{f700}", NSEventModifierFlags::Option),
            Action::Postpone => ("p", NSEventModifierFlags::Control),
            Action::PostponeUntil => ("p", NSEventModifierFlags::Option),
            Action::Stuck => ("j", NSEventModifierFlags::empty()),
        };
        let item = b.item(&menu, action.title(), sel!(performRowAction:), key, own);
        item.setKeyEquivalentModifierMask(command | extra);
        item.setTag(tag as isize);
    }

    b.separator(&menu);
    b.item(&menu, strings::START_FREE, sel!(focusFreely:), "", own);
    b.item(&menu, strings::ADJUST, sel!(adjustPlan:), "k", own);

    let menu = b.menu(strings::MENU_VIEW);
    for (index, section) in Section::ALL.into_iter().enumerate() {
        let key = (index + 1).to_string();
        b.item(&menu, section.title(), sel!(showSection:), &key, own)
            .setTag(index as isize);
    }
    b.separator(&menu);
    // Arrows, as AppKit names them. The tag is the direction.
    for (title, key, direction) in [
        (strings::PREVIOUS, "\u{f702}", -1),
        (strings::GO_TODAY, "t", 0),
        (strings::NEXT, "\u{f703}", 1),
    ] {
        let item = b.item(&menu, title, sel!(moveAgenda:), key, own);
        item.setKeyEquivalentModifierMask(command | NSEventModifierFlags::Option);
        item.setTag(direction);
    }
    b.separator(&menu);
    let full_screen = sel!(toggleFullScreen:);
    b.item(&menu, strings::MENU_FULL_SCREEN, full_screen, "f", None)
        .setKeyEquivalentModifierMask(command | NSEventModifierFlags::Control);

    let menu = b.menu(strings::MENU_WINDOW);
    let minimize = sel!(performMiniaturize:);
    b.item(&menu, strings::MENU_MINIMIZE, minimize, "m", None);
    app.setWindowsMenu(Some(&menu));

    app.setMainMenu(Some(&bar));
}
