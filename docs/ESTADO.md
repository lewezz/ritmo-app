# Ritmo status

Updated: 2026-12-29

| Phase | Status |
|---|---|
| M0 — technical proof | Implemented. **Manual check** of VoiceOver and focus pending |
| M1 — vertical flow | Implemented; criteria verified by automatic tests |
| M2 — planner and Today | Implemented; criteria verified by automatic tests |
| M3 — agenda and 0.1 | Implemented; criteria verified by automatic tests |
| M4 — complete organisation | Implemented; criteria verified by automatic tests and, for reminders, on this Mac |
| M5 — reliability and privacy | **In progress**: search, export, backup, restore and measurements and reproducible build done; **manual checks** and a test on macOS 14 pending |

Not labelled 0.1: M0 still needs its manual check, and nobody has tested the app by hand.

## Environment

macOS 27.2.1 (26B131), arm64, Command Line Tools with SDK 27.2, Xcode not used.
rustc/cargo 1.101.0 installed with rustup, minimal profile. Declared MSRV 1.89 (required
by `rusqlite` and `uuid`), not tested.

## Verified

`scripts/check.sh`, all green: format, 141 tests, clippy with `-D warnings`, release
bundle signed ad hoc and smoke test.

- **Domain (56):** appointments that repeat across clock changes, search without case nor accents, rules, next step of a project, projects on hold, weekdays, active time of a
  session, which reminders must be pending, ranking, capacity, work hours, overlapping
  appointments, midnight, clock changes (also at midnight), tasks that only fit in pieces, blocks that
  are not counted twice, and deadlines with a time.
- **Presentation and forms (33).**
- **Temporary SQLite (52):** one automatic backup a day, backup and restore round trip, nine kinds of invalid backup
  that change nothing, a damaged database, an export with every column, 1,000 records, migration from the first and third schemas, links between
  projects, tasks and notes, inbox to note and back, routines without backlog, sessions
  that are interrupted and never complete a task, reopening, atomicity with a simulated
  failure, undo, conflicts, damaged file, conversion to appointment and back,
  and a whole day reopening the app between steps.
- **Smoke:** real window with key events and menus, from an `.app`: capture, conversion,
  plan, work hours, time block, appointments with an overlap, moving through dates,
  a project with a note, a routine, focus sessions (also killed and quit), the review, search,
  export, backup and restore,
  `kill -9` and persistence, draft, failing storage, dark mode and normal quit.
- **Reminders on this Mac** (smoke, provisional permission): seven pending for a daily
  routine, still seven with the new time after editing, and a task reminder delivered once
  while the app was closed.
- Two smoke steps need the keyboard (Return in a form, ⌘Z while typing). If someone is using
  another app they are reported as skipped. In the last run **none was skipped**.
- **Times** (`scripts/measure.sh`, optimised build, 1,000 tasks, entries, notes and
  appointments; three runs on this Mac): launch to window with data 358–377 ms, drawing
  Inbox, Tasks or Today 30–38 ms, search 18 ms, capture to confirmation 131–132 ms
  (measured in steps of 30 ms). They are not first launches after starting the Mac.
- **Release** (`scripts/check-release.sh`): built here and in a copy in another folder, both
  bundles are identical. The binary has no folders of the computer that built it, only links
  libraries of the system and declares macOS 14.0. Same computer and compiler: another
  version of Rust or of the SDK would give a different one.
- **Smallest window** (770 × 500, dark): Today and Review fit in the pictures.
- **Licenses** of the dependencies: MIT, Apache-2.0, Zlib and Unicode-3.0.
- **Offline:** the whole smoke flow also passes with the network denied by `sandbox-exec`,
  and the release app opens no sockets.
- **Upgrade:** the release app upgrades a hand-made database of M3 (schema 3) to schema 6, and that one to schema 7,
  with identical records and no integrity errors.

## Not verified (needs a person)

The session could not capture the screen nor control other apps. The smoke test runs
inside the process and does not replace this:

- [ ] VoiceOver: capture field, lists, Today card and forms, and that it says the status
      messages and the errors of the forms. They are sent to it, but nobody has heard them.
- [ ] Keyboard-only use, tab order and visible focus.
- [ ] Look on screen. In the smoke pictures the sidebar selection is black; it seems an
      effect of drawing it off screen.
- [ ] The permission alert of macOS, refusing it, and opening Ritmo from a notification.
- [ ] Dead keys (´ + a), mouse, the menu of a row with a real right click, double click, and that headings cannot be selected.
- [ ] Full screen, long texts, and the smallest window with a full card.
- [ ] The panels of File › Export, Back Up and Restore, and the confirmation of the latter.
      The smoke test sends their commands without opening them.
- [ ] Alerts when the data cannot be opened (Try Again / Restore Backup / Quit) and when the draft cannot
      be saved while quitting.
- [ ] macOS 14: the declared minimum, but it has only run on 27.2.
- [ ] Date pickers with the keyboard, and the end moving along with the start.

## Known limitations

- "Reserve Time", "Start" and "Postpone Until" have no button in some lists: they are in the
  Item menu and in the menu of the row (right click).
- One range of work hours per day, within the same date (no night shifts).
- Without work hours, appointments are shown but not subtracted from the available time.
- Appointments repeat every day, week or two weeks, not every month. Editing one changes
  all its dates; a single one can only be skipped. Their reminders stop after four weeks
  without opening the app. Routines can only be marked for today.
- The reminder of a routine follows the clock; if the app is not opened for four weeks after
  marking one early, that weekday stops being reminded until it is opened.
- Sleeping less than three minutes during a session counts as active time.
- Finished sessions are stored but their history is not shown.
- A project has no order of its own for its tasks, and notes have no formatting.
- Search does not look at the original text of entries already made a task, appointment or
  note, only at the result.
- Automatic backups are never deleted and are on the same disk as the data. The export cannot be imported.
- Only for Apple silicon (arm64). Signed ad hoc: not notarised, for local use.
- Interface only in English.

## Next

1. The manual checks above. They need a person, and block labelling 0.1 and 0.2 and closing M5.
2. macOS 14: needs a computer or a virtual machine with it.
3. M6, the pilot with real obligations, which only the user can do.
