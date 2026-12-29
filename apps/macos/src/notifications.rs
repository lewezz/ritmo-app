//! Local reminders with UserNotifications.
//!
//! The system calls back on its own threads: every callback only takes plain
//! values out and hops to the main thread. The system also keeps the pending
//! requests, so they arrive while the app is closed.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;

use block2::{DynBlock, RcBlock};
use chrono::{Datelike, Timelike, Weekday};
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, define_class, msg_send};
use objc2_foundation::{
    NSArray, NSBundle, NSDateComponents, NSError, NSInteger, NSString, NSTimeZone,
};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNCalendarNotificationTrigger,
    UNMutableNotificationContent, UNNotification, UNNotificationPresentationOptions,
    UNNotificationRequest, UNNotificationResponse, UNNotificationSettings, UNNotificationSound,
    UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use ritmo_core::{ReminderTime, Timestamp};

use crate::controller::{Controller, with_controller};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    /// Not running as an app, or with a test profile.
    Unavailable,
    /// The system has not answered yet.
    Unknown,
    NotAsked,
    Denied,
    Allowed,
}

/// A reminder with the text the user will read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Adding another one with the same key replaces it.
    pub key: String,
    pub time: ReminderTime,
    pub title: String,
    pub body: String,
}

define_class!(
    // SAFETY:
    // - NSObject has no subclassing requirements.
    // - `Delegate` does not implement `Drop`.
    #[unsafe(super = NSObject)]
    struct Delegate;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the signatures match the protocol. The class has no state, so it
    // can be called on any thread.
    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// Without this, nothing would be shown while the app is in front.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            done.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            _response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            on_main(Controller::open_today);
            done.call(());
        }
    }
);

fn on_main(work: impl FnOnce(&Controller) + Send + 'static) {
    DispatchQueue::main().exec_async(move || {
        with_controller(work);
    });
}

struct Center {
    center: Retained<UNUserNotificationCenter>,
    /// The center does not keep it alive.
    _delegate: Retained<Delegate>,
}

pub struct Notifications {
    center: Option<Center>,
    permission: Cell<Permission>,
    /// What the system was last asked to keep.
    scheduled: RefCell<Vec<Notice>>,
    /// The pending ones have been compared with the wanted ones.
    checked: Cell<bool>,
    /// Keys and hours of the pending requests, as last read.
    #[cfg(feature = "smoke")]
    pub pending: RefCell<Vec<(String, NSInteger)>>,
    #[cfg(feature = "smoke")]
    pub delivered: RefCell<Vec<String>>,
}

impl Notifications {
    /// Must be called before the app finishes launching, so that opening the
    /// app from a reminder is not missed.
    pub fn new(enabled: bool) -> Self {
        // Without a bundle identifier, asking for the center raises an exception.
        let bundled = NSBundle::mainBundle().bundleIdentifier().is_some();
        let center = (enabled && bundled).then(|| {
            let center = UNUserNotificationCenter::currentNotificationCenter();
            // SAFETY: the signature of NSObject's `init` is correct.
            let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(), init] };
            center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            Center {
                center,
                _delegate: delegate,
            }
        });
        let permission = match center {
            Some(_) => Permission::Unknown,
            None => Permission::Unavailable,
        };
        Self {
            center,
            permission: Cell::new(permission),
            scheduled: RefCell::default(),
            checked: Cell::new(false),
            #[cfg(feature = "smoke")]
            pending: RefCell::default(),
            #[cfg(feature = "smoke")]
            delivered: RefCell::default(),
        }
    }

    pub fn permission(&self) -> Permission {
        self.permission.get()
    }

    pub fn set_permission(&self, permission: Permission) {
        self.permission.set(permission);
        if permission != Permission::Allowed {
            // The system drops them: they are sent again if it changes.
            self.scheduled.take();
            self.checked.set(false);
        }
    }

    /// Reads the permission, which the user can change at any time. The answer
    /// arrives at [`Controller::permission_read`].
    pub fn read_permission(&self) {
        let Some(Center { center, .. }) = &self.center else {
            return;
        };
        let answer = RcBlock::new(|settings: NonNull<UNNotificationSettings>| {
            // SAFETY: the system passes a valid object that outlives the call.
            let status = unsafe { settings.as_ref() }.authorizationStatus();
            let permission = match status {
                UNAuthorizationStatus::NotDetermined => Permission::NotAsked,
                UNAuthorizationStatus::Denied => Permission::Denied,
                _ => Permission::Allowed,
            };
            on_main(move |controller| controller.permission_read(permission));
        });
        center.getNotificationSettingsWithCompletionHandler(&answer);
    }

    /// Shows the question of the system, which it only shows once.
    pub fn ask_permission(&self) {
        let Some(Center { center, .. }) = &self.center else {
            return;
        };
        let options = UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound;
        // The smoke test must not wait for a person: these arrive silently.
        #[cfg(feature = "smoke")]
        let options = options | UNAuthorizationOptions::Provisional;
        let answer = RcBlock::new(|_granted: Bool, _error: *mut NSError| {
            on_main(Controller::read_permission);
        });
        center.requestAuthorizationWithOptions_completionHandler(options, &answer);
    }

    /// Leaves exactly `wanted` pending. Does nothing without permission.
    pub fn sync(&self, wanted: Vec<Notice>, now: Timestamp) {
        let Some(Center { center, .. }) = &self.center else {
            return;
        };
        if self.permission.get() != Permission::Allowed {
            return;
        }
        let before = self.scheduled.replace(wanted.clone());
        // The first time the pending ones are read even if nothing is wanted.
        if self.checked.replace(true) && before == wanted {
            return;
        }
        for notice in wanted.iter().filter(|notice| !before.contains(notice)) {
            if matches!(notice.time, ReminderTime::At(at) if at <= now) {
                continue;
            }
            let failed = RcBlock::new(|error: *mut NSError| {
                if !error.is_null() {
                    on_main(Controller::reminder_failed);
                }
            });
            center.addNotificationRequest_withCompletionHandler(&request(notice), Some(&failed));
        }
        let answer = RcBlock::new(|pending: NonNull<NSArray<UNNotificationRequest>>| {
            // SAFETY: the system passes a valid array that outlives the call.
            let pending = unsafe { pending.as_ref() };
            let keys: Vec<String> = pending.iter().map(|r| r.identifier().to_string()).collect();
            on_main(move |controller| controller.pending_read(keys));
        });
        center.getPendingNotificationRequestsWithCompletionHandler(&answer);
    }

    /// Removes the pending ones that are no longer wanted. Compared on the main
    /// thread with the latest list, so one just added is never removed.
    pub fn remove_stale(&self, pending: Vec<String>) {
        let Some(Center { center, .. }) = &self.center else {
            return;
        };
        let stale: Vec<_> = {
            let scheduled = self.scheduled.borrow();
            let wanted = |key: &String| scheduled.iter().any(|notice| notice.key == *key);
            let stale = pending.iter().filter(|key| !wanted(key));
            stale.map(|key| NSString::from_str(key)).collect()
        };
        if !stale.is_empty() {
            let stale = NSArray::from_retained_slice(&stale);
            center.removePendingNotificationRequestsWithIdentifiers(&stale);
        }
    }

    #[cfg(feature = "smoke")]
    pub fn read_all(&self) {
        let Some(Center { center, .. }) = &self.center else {
            return;
        };
        let answer = RcBlock::new(|pending: NonNull<NSArray<UNNotificationRequest>>| {
            // SAFETY: the system passes a valid array that outlives the call.
            let pending = unsafe { pending.as_ref() };
            let hour = |request: &UNNotificationRequest| {
                let trigger = request.trigger()?;
                let trigger = trigger.downcast::<UNCalendarNotificationTrigger>().ok()?;
                Some(trigger.dateComponents().hour())
            };
            let found: Vec<_> = pending
                .iter()
                .map(|r| (r.identifier().to_string(), hour(&r).unwrap_or(-1)))
                .collect();
            on_main(move |c| {
                c.notifications().pending.replace(found);
            });
        });
        center.getPendingNotificationRequestsWithCompletionHandler(&answer);
        let answer = RcBlock::new(|delivered: NonNull<NSArray<UNNotification>>| {
            // SAFETY: as above.
            let delivered = unsafe { delivered.as_ref() };
            let found: Vec<_> = delivered
                .iter()
                .map(|n| n.request().identifier().to_string())
                .collect();
            on_main(move |c| {
                c.notifications().delivered.replace(found);
            });
        });
        center.getDeliveredNotificationsWithCompletionHandler(&answer);
    }

    #[cfg(feature = "smoke")]
    pub fn remove_all(&self) {
        if let Some(Center { center, .. }) = &self.center {
            center.removeAllPendingNotificationRequests();
            center.removeAllDeliveredNotifications();
        }
    }
}

fn request(notice: &Notice) -> Retained<UNNotificationRequest> {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&notice.title));
    content.setBody(&NSString::from_str(&notice.body));
    content.setSound(Some(&UNNotificationSound::defaultSound()));

    let parts = NSDateComponents::new();
    let repeats = match notice.time {
        ReminderTime::At(at) => {
            // In UTC, so that it is the same instant if the user travels.
            parts.setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(0)));
            parts.setYear(at.year() as NSInteger);
            parts.setMonth(at.month() as NSInteger);
            parts.setDay(at.day() as NSInteger);
            parts.setHour(at.hour() as NSInteger);
            parts.setMinute(at.minute() as NSInteger);
            parts.setSecond(at.second() as NSInteger);
            false
        }
        ReminderTime::Weekly(day, time) => {
            parts.setWeekday(system_weekday(day));
            parts.setHour(time.hour() as NSInteger);
            parts.setMinute(time.minute() as NSInteger);
            true
        }
    };
    let trigger =
        UNCalendarNotificationTrigger::triggerWithDateMatchingComponents_repeats(&parts, repeats);
    UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&notice.key),
        &content,
        Some(&trigger),
    )
}

/// Sunday is 1.
fn system_weekday(day: Weekday) -> NSInteger {
    day.num_days_from_sunday() as NSInteger + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weeks_start_on_sunday_for_the_system() {
        assert_eq!(system_weekday(Weekday::Sun), 1);
        assert_eq!(system_weekday(Weekday::Mon), 2);
        assert_eq!(system_weekday(Weekday::Sat), 7);
    }
}
