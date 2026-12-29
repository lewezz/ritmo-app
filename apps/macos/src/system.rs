//! Small services provided by the system: folders, time zone, date formats, arguments.

use std::path::PathBuf;

use chrono::{NaiveDate, NaiveTime, TimeZone};
use chrono_tz::Tz;
use objc2::rc::Retained;
use objc2_foundation::{
    NSDate, NSDateFormatter, NSDateFormatterStyle, NSFileManager, NSSearchPathDirectory,
    NSSearchPathDomainMask, NSTimeZone,
};
use ritmo_core::{LocalDay, Timestamp};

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

pub fn timezone() -> Tz {
    // The system can report offsets such as "GMT+0100", which are not IANA names.
    let name = NSTimeZone::localTimeZone().name().to_string();
    name.parse().unwrap_or(Tz::UTC)
}

/// Noon of a calendar date in the current zone: a safe instant for date pickers,
/// because no zone changes its clock at midday.
pub fn noon(date: NaiveDate) -> Retained<NSDate> {
    let noon = date.and_time(NaiveTime::MIN) + chrono::Duration::hours(12);
    let seconds = timezone()
        .from_local_datetime(&noon)
        .earliest()
        .map_or_else(|| noon.and_utc().timestamp(), |at| at.timestamp());
    NSDate::dateWithTimeIntervalSince1970(seconds as f64)
}

/// Calendar date of an instant in the current zone.
pub fn local_date(date: &NSDate) -> Option<NaiveDate> {
    let seconds = date.timeIntervalSince1970().floor() as i64;
    let at = chrono::DateTime::from_timestamp(seconds, 0)?;
    Some(at.with_timezone(&timezone()).date_naive())
}

/// Dates written according to the system locale.
pub struct SystemDates(Retained<NSDateFormatter>);

impl SystemDates {
    pub fn new() -> Self {
        let formatter = NSDateFormatter::new();
        formatter.setDateStyle(NSDateFormatterStyle::MediumStyle);
        formatter.setTimeStyle(NSDateFormatterStyle::NoStyle);
        Self(formatter)
    }
}

impl DateText for SystemDates {
    fn day(&self, due: &LocalDay) -> String {
        self.0.stringFromDate(&noon(due.date)).to_string()
    }

    fn instant(&self, at: Timestamp) -> String {
        let date = NSDate::dateWithTimeIntervalSince1970(at.timestamp() as f64);
        self.0.stringFromDate(&date).to_string()
    }
}
