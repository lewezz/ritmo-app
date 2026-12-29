# ADR-008 — Search, export, backup and restore

Date: 2026-12-29 · Status: accepted

**Search** runs in memory on the snapshot, without case nor accents (`unicode-normalization`):
every word must be in some text of the record. An index in SQLite is not needed for the
measured sizes.

**The backup is a SQLite file**, made with the backup API and turned into a single file
without WAL. It is checked before it takes its final name.

**Restoring replaces, never merges.** The chosen file is only read. Its copy, in the data
folder, is migrated, checked (`integrity_check`, foreign keys) and every record is read by
the rules of the domain. Then the current data is saved in `Backups`, the database is closed
and the copy takes its place with a rename. Any failure before that changes nothing, and it
is refused if another program has the database open. The capture draft stays and the undo
history is emptied. The app never deletes anything in `Backups`.

**One automatic backup a day**, made on opening or when the date changes, by the storage
thread and once the window can be used. It has the state from before the first changes of that
date. If it fails it is said once and nothing else stops. All are kept: deleting data without
being asked is against the rules of the project, so the user decides.

**A damaged database** can be replaced from the alert shown when it cannot be opened. Its
files are first copied as they are to `Backups`.

**The export is JSON, for other programs.** It is not a backup: Ritmo does not import it.
`"format": "ritmo-export"`, `"version": 1`; one list per kind of record with the names of the
database; instants in microseconds since 1970 (UTC); dates and times of the wall clock as
text, with their zone. It is built by one SQL statement (`export.sql`), so `serde` is not
needed. A test fails if a column is missing in it.

**Both are readable by anyone who has the file.** They are created with mode 0600 and are not
encrypted, which the app says when it saves them. Neither can replace the open database.
