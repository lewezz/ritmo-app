//! Small services provided by the system: folders, time zone, date formats, arguments.

use std::path::{Path, PathBuf};

use chrono::{NaiveDate, NaiveTime};
use chrono_tz::Tz;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAccessibilityAnnouncementKey, NSAccessibilityAnnouncementRequestedNotification,
    NSAccessibilityPostNotificationWithUserInfo, NSAccessibilityPriorityKey,
    NSAccessibilityPriorityLevel, NSModalResponseOK, NSOpenPanel, NSSavePanel, NSWindow,
};
use objc2_foundation::{
    NSDate, NSDateFormatter, NSDateFormatterStyle, NSDictionary, NSFileManager, NSNumber,
    NSSearchPathDirectory, NSSearchPathDomainMask, NSString, NSTimeZone, NSURL,
};
use ritmo_core::{Timestamp, local_instant};

use crate::presenter::DateText;

/// `~/Library/Application Support/Ritmo`, as resolved by the system.
pub fn default_data_dir() -> std::io::Result<PathBuf> {
    let url = NSFileManager::defaultManager()
        .URLForDirectory_inDomain_appropriateForURL_create_error(
            NSSearchPathDirectory::ApplicationSupportDirectory,
            NSSearchPathDomainMask::UserDomainMask,
            None,
            true,
        )
        .map_err(|e| std::io::Error::other(e.localizedDescription().to_string()))?;
    let path = url
        .path()
        .ok_or_else(|| std::io::Error::other("Application Support has no path"))?;
    Ok(PathBuf::from(path.to_string()).join("Ritmo"))
}

/// Makes VoiceOver say something that appears away from where the user is.
pub fn announce(text: &str, urgent: bool, window: &NSWindow) {
    let priority = if urgent {
        NSAccessibilityPriorityLevel::High
    } else {
        NSAccessibilityPriorityLevel::Medium
    };
    let text = NSString::from_str(text);
    let priority = NSNumber::numberWithInteger(priority.0);
    // SAFETY: the constants are immutable. A window can post announcements, and
    // the values have the types their keys document: a string and a number.
    unsafe {
        let info = NSDictionary::from_slices::<NSString>(
            &[NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey],
            &[text.as_ref() as &AnyObject, priority.as_ref()],
        );
        NSAccessibilityPostNotificationWithUserInfo(
            window,
            NSAccessibilityAnnouncementRequestedNotification,
            Some(&info),
        );
    }
}

/// Where to write a file. The panel asks before replacing one.
pub fn ask_destination(name: &str, mtm: MainThreadMarker) -> Option<PathBuf> {
    let panel = NSSavePanel::savePanel(mtm);
    panel.setNameFieldStringValue(&NSString::from_str(name));
    chosen(&panel)
}

pub fn ask_file(folder: Option<&Path>, mtm: MainThreadMarker) -> Option<PathBuf> {
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(false);
    if let Some(folder) = folder.filter(|folder| folder.is_dir()) {
        let folder = NSString::from_str(&folder.to_string_lossy());
        panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&folder)));
    }
    chosen(&panel)
}

fn chosen(panel: &NSSavePanel) -> Option<PathBuf> {
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    let path = panel.URL()?.path()?;
    Some(PathBuf::from(path.to_string()))
}

pub fn timezone() -> Tz {
    // The system can report offsets such as "GMT+0100", which are not IANA names.
    let name = NSTimeZone::localTimeZone().name().to_string();
    name.parse().unwrap_or(Tz::UTC)
}

/// Noon of a calendar date in the current zone: a safe instant for date pickers,
/// because no zone changes its clock at midday.
pub fn noon(date: NaiveDate) -> Retained<NSDate> {
    let noon = NaiveTime::from_hms_opt(12, 0, 0).unwrap_or(NaiveTime::MIN);
    self::date(local_instant(date, noon, timezone()))
}

/// Value of a picker that only shows a time. The date is arbitrary: one on
/// which no zone changes its clock.
pub fn clock(time: NaiveTime) -> Retained<NSDate> {
    let date = NaiveDate::from_ymd_opt(2001, 1, 15).unwrap_or_default();
    self::date(local_instant(date, time, timezone()))
}

/// Time of day shown by a picker, to the minute.
pub fn clock_time(date: &NSDate) -> NaiveTime {
    timestamp(date).with_timezone(&timezone()).time()
}

pub fn date(at: Timestamp) -> Retained<NSDate> {
    NSDate::dateWithTimeIntervalSince1970(at.timestamp() as f64)
}

/// Instant shown by a picker. Pickers show minutes, so seconds are dropped.
pub fn timestamp(date: &NSDate) -> Timestamp {
    let seconds = date.timeIntervalSince1970().floor() as i64;
    Timestamp::from_timestamp(seconds - seconds.rem_euclid(60), 0).unwrap_or_default()
}

/// Calendar date of an instant in the current zone.
pub fn local_date(date: &NSDate) -> Option<NaiveDate> {
    let seconds = date.timeIntervalSince1970().floor() as i64;
    let at = chrono::DateTime::from_timestamp(seconds, 0)?;
    Some(at.with_timezone(&timezone()).date_naive())
}

/// Dates written according to the system locale.
pub struct SystemDates {
    day: Retained<NSDateFormatter>,
    long_day: Retained<NSDateFormatter>,
    time: Retained<NSDateFormatter>,
}

impl SystemDates {
    pub fn new() -> Self {
        use NSDateFormatterStyle as Style;
        let formatter = |date, time| {
            let formatter = NSDateFormatter::new();
            formatter.setDateStyle(date);
            formatter.setTimeStyle(time);
            formatter
        };
        Self {
            day: formatter(Style::MediumStyle, Style::NoStyle),
            long_day: formatter(Style::FullStyle, Style::NoStyle),
            time: formatter(Style::NoStyle, Style::ShortStyle),
        }
    }
}

impl DateText for SystemDates {
    fn day(&self, date: NaiveDate) -> String {
        self.day.stringFromDate(&noon(date)).to_string()
    }

    fn long_day(&self, date: NaiveDate) -> String {
        self.long_day.stringFromDate(&noon(date)).to_string()
    }

    fn time(&self, at: Timestamp) -> String {
        self.time.stringFromDate(&date(at)).to_string()
    }
}
