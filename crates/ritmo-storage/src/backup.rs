//! Copies of the data: export, backup and restore.
//!
//! No file is ever half replaced: everything is written to a temporary one in
//! the same folder, which takes the final name once it is complete.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use ritmo_app::{Records, Repository, RepositoryError};
use ritmo_core::{EventDraft, EventId, NoteDraft, NoteId, ProjectDraft, ProjectId};
use ritmo_core::{RoutineDraft, RoutineId, Timestamp};
use rusqlite::backup::Progress;
use rusqlite::{Connection, MAIN_DB};
use uuid::Uuid;

use crate::migrations::is_ritmo;
use crate::{Result, SqliteRepository, storage_error};

/// Folder, next to the database, for the automatic backups and for what a
/// restore replaces. Nothing in it
/// is ever removed by the app.
const FOLDER: &str = "Backups";

fn io_error(error: io::Error) -> RepositoryError {
    RepositoryError::Storage(Box::new(error))
}

/// `path` with a suffix, as SQLite names the files that go with a database.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    }
}

/// Only the user can read it: it contains everything they wrote.
fn create_private(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

/// File that disappears, with those SQLite adds to it, unless it is put in place.
struct Temporary(PathBuf);

impl Temporary {
    fn beside(path: &Path) -> Result<(Self, File)> {
        let name = format!(".ritmo-{}.tmp", Uuid::new_v4());
        let path = folder_of(path).join(name);
        let file = create_private(&path).map_err(io_error)?;
        Ok((Self(path), file))
    }

    /// Atomic: at any moment there is either the previous file or this one.
    fn put_in_place(self, path: &Path) -> Result<()> {
        let sync = |path: &Path| File::open(path).and_then(|file| file.sync_all());
        sync(&self.0)
            .and_then(|()| fs::rename(&self.0, path))
            .map_err(io_error)?;
        // The change is already done: a folder that cannot be synced is no failure.
        let _ = sync(folder_of(path));
        Ok(())
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let _ = fs::remove_file(with_suffix(&self.0, suffix));
        }
    }
}

/// Leaves everything in the main file, and fails if another program has it open.
fn into_single_file(connection: &Connection) -> Result<()> {
    connection.flush_prepared_statement_cache();
    let mode: String = connection
        .query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))
        .map_err(storage_error)?;
    if mode == "delete" {
        Ok(())
    } else {
        Err(io_error(io::Error::other("the database is in use")))
    }
}

fn check(connection: &Connection) -> Result<()> {
    let result: String = connection
        .query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))
        .map_err(storage_error)?;
    let orphans: i64 = connection
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .map_err(storage_error)?;
    if result != "ok" {
        return Err(RepositoryError::Corrupt(result));
    }
    if orphans > 0 {
        return Err(RepositoryError::Corrupt(format!("{orphans} broken links")));
    }
    Ok(())
}

/// Copy of a backup, checked and with the current schema, in the folder of the
/// database it is going to replace. The backup itself is only read.
fn candidate(database: &Path, source: &Path) -> Result<Temporary> {
    let (copy, mut file) = Temporary::beside(database)?;
    let mut original = File::open(source).map_err(io_error)?;
    io::copy(&mut original, &mut file).map_err(io_error)?;
    drop(file);
    // The latest changes of a database that was not closed properly.
    match File::open(with_suffix(source, "-wal")) {
        Ok(mut original) => {
            let mut file = create_private(&with_suffix(&copy.0, "-wal")).map_err(io_error)?;
            io::copy(&mut original, &mut file).map_err(io_error)?;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(io_error(error)),
    }

    let connection = Connection::open(&copy.0).map_err(storage_error)?;
    // An empty file would otherwise pass for a new database.
    if !is_ritmo(&connection)? {
        return Err(RepositoryError::Corrupt("not a Ritmo database".into()));
    }
    let repository = SqliteRepository::prepare(connection, &copy.0)?;
    check(&repository.connection)?;
    repository.read_everything().map_err(|error| match error {
        RepositoryError::Storage(error) => RepositoryError::Corrupt(error.to_string()),
        other => other,
    })?;
    into_single_file(&repository.connection)?;
    Ok(copy)
}

/// Where to keep what is about to be replaced.
fn kept(database: &Path, reason: &str, now: Timestamp) -> Result<PathBuf> {
    let folder = folder_of(database).join(FOLDER);
    fs::create_dir_all(&folder).map_err(io_error)?;
    let moment = now.format("%Y-%m-%d-%H%M%S");
    let id = Uuid::new_v4().simple().to_string();
    Ok(folder.join(format!("{reason}-{moment}-{}.sqlite3", &id[..6])))
}

impl SqliteRepository {
    /// Every record must be readable by the rules of the domain.
    fn read_everything(&self) -> Result<()> {
        self.inbox_items()?;
        self.tasks()?;
        Records::<EventId, EventDraft>::all(self)?;
        Records::<NoteId, NoteDraft>::all(self)?;
        Records::<ProjectId, ProjectDraft>::all(self)?;
        Records::<RoutineId, RoutineDraft>::all(self)?;
        self.routine_records(NaiveDate::MIN)?;
        self.open_session()?;
        self.last_review()?;
        self.last_use()?;
        self.capture_draft()?;
        let dates: Vec<String> = self
            .connection
            .prepare("SELECT local_date FROM daily_plans")
            .and_then(|mut dates| dates.query_map([], |row| row.get(0))?.collect())
            .map_err(storage_error)?;
        for date in dates {
            let date = date
                .parse()
                .map_err(|e| RepositoryError::Corrupt(format!("plan {date}: {e}")))?;
            self.plan(date)?;
        }
        Ok(())
    }

    /// Replacing the open database with a copy would lose data.
    fn refuse_own_file(&self, path: &Path) -> Result<()> {
        let Ok(chosen) = fs::metadata(path) else {
            return Ok(());
        };
        let own = ["", "-wal", "-shm"].iter().any(|suffix| {
            fs::metadata(with_suffix(&self.path, suffix))
                .is_ok_and(|own| (own.dev(), own.ino()) == (chosen.dev(), chosen.ino()))
        });
        if own {
            Err(RepositoryError::OwnFile)
        } else {
            Ok(())
        }
    }

    pub(crate) fn write_export(&self, path: &Path, now: Timestamp) -> Result<()> {
        self.refuse_own_file(path)?;
        let json: String = self
            .connection
            .query_row(
                include_str!("export.sql"),
                [now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)],
                |row| row.get(0),
            )
            .map_err(storage_error)?;
        let (temporary, mut file) = Temporary::beside(path)?;
        io::Write::write_all(&mut file, json.as_bytes()).map_err(io_error)?;
        temporary.put_in_place(path)
    }

    pub(crate) fn write_backup(&self, path: &Path) -> Result<()> {
        self.refuse_own_file(path)?;
        let (temporary, _) = Temporary::beside(path)?;
        self.connection
            .backup(MAIN_DB, &temporary.0, None::<fn(Progress)>)
            .map_err(storage_error)?;
        let copy = Connection::open(&temporary.0).map_err(storage_error)?;
        into_single_file(&copy)?;
        check(&copy)?;
        drop(copy);
        temporary.put_in_place(path)
    }

    pub(crate) fn write_backup_of_day(&self, date: NaiveDate) -> Result<()> {
        let folder = folder_of(&self.path).join(FOLDER);
        let path = folder.join(format!("automatic-{date}.sqlite3"));
        if path.try_exists().map_err(io_error)? {
            return Ok(());
        }
        fs::create_dir_all(&folder).map_err(io_error)?;
        self.write_backup(&path)
    }

    pub(crate) fn restore_from(&mut self, source: &Path, now: Timestamp) -> Result<()> {
        self.refuse_own_file(source)?;
        let new = candidate(&self.path, source)?;
        self.write_backup(&kept(&self.path, "before-restore", now)?)?;
        into_single_file(&self.connection)?;
        // Closes the database. Without tables, nothing can seem saved in this
        // one if the real one cannot be opened again.
        self.connection = Connection::open_in_memory().map_err(storage_error)?;
        let replaced = new.put_in_place(&self.path);
        *self = Self::open(&self.path)?;
        replaced
    }

    /// Opens a backup in place of a database that cannot be opened. The files
    /// of the latter are kept as they are.
    pub fn open_restoring(path: &Path, source: &Path, now: Timestamp) -> Result<Self> {
        let new = candidate(path, source)?;
        let kept = kept(path, "damaged", now)?;
        let suffixes = ["", "-wal", "-shm"];
        for suffix in suffixes {
            match fs::copy(with_suffix(path, suffix), with_suffix(&kept, suffix)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(io_error(error));
                }
                _ => {}
            }
        }
        // They belong to the replaced file and would damage the new one.
        for suffix in &suffixes[1..] {
            match fs::remove_file(with_suffix(path, suffix)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(io_error(error));
                }
                _ => {}
            }
        }
        new.put_in_place(path)?;
        Self::open(path)
    }
}
