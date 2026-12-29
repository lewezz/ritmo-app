# Ritmo status

Updated: 2026-12-29

| Phase | Status |
|---|---|
| M0 — technical proof | Implemented. **Manual check** of VoiceOver and focus pending |
| M1 — vertical flow | Implemented; criteria verified by automatic tests |
| M2 — planner and Today | Implemented; criteria verified by automatic tests |
| M3 — agenda and 0.1 | Implemented; criteria verified by automatic tests |
| M4 — complete organisation | Implemented; criteria verified by automatic tests and, for reminders, on this Mac |
| M5 — reliability and privacy | **In progress**: search done; export, backup and restore, measurements pending |

Not labelled 0.1: M0 still needs its manual check, and nobody has tested the app by hand.

## Environment

macOS 27.2.1 (26B131), arm64, Command Line Tools with SDK 27.2, Xcode not used.
rustc/cargo 1.101.0 installed with rustup, minimal profile. Declared MSRV 1.89 (required
by `rusqlite` and `uuid`), not tested.

## Verified

`scripts/check.sh`, all green: format, 123 tests, clippy with `-D warnings`, release
bundle signed ad hoc and smoke test.

- **Domain (51):** search without case nor accents, rules, next step of a project, projects on hold, weekdays, active time of a
  session, which reminders must be pending, ranking, capacity, work hours, overlapping
  appointments, midnight, clock changes (also at midnight), tasks that only fit in pieces, blocks that
  are not counted twice, and deadlines with a time.
- **Presentation and forms (32).**
- **Temporary SQLite (40):** migration from the first and third schemas, links between
  projects, tasks and notes, inbox to note and back, routines without backlog, sessions
  that are interrupted and never complete a task, reopening, atomicity with a simulated
  failure, undo, conflicts, damaged file, conversion to appointment and back,
  and a whole day reopening the app between steps.
- **Smoke:** real window with key events and menus, from an `.app`: capture, conversion,
  plan, work hours, time block, appointments with an overlap, moving through dates,
  a project with a note, a routine, focus sessions (also killed and quit), the review, search,
  `kill -9` and persistence, draft, failing storage, dark mode and normal quit.
- **Reminders on this Mac** (smoke, provisional permission): seven pending for a daily
  routine, still seven with the new time after editing, and a task reminder delivered once
  while the app was closed.
- Two smoke steps need the keyboard (Return in a form, ⌘Z while typing). If someone is using
  another app they are reported as skipped. They passed in the first delivery of M4 and were
  **skipped in the last run**.
- **Offline:** the whole smoke flow also passes with the network denied by `sandbox-exec`,
  and the release app opens no sockets.
- **Upgrade:** the release app upgrades a hand-made database of M3 (schema 3) to schema 6
  with identical records and no integrity errors.

## Not verified (needs a person)

The session could not capture the screen nor control other apps. The smoke test runs
inside the process and does not replace this:

- [ ] VoiceOver: capture field, lists, Today card and forms.
- [ ] Keyboard-only use, tab order and visible focus.
- [ ] Look on screen. In the smoke pictures the sidebar selection is black; it seems an
      effect of drawing it off screen.
- [ ] The permission alert of macOS, refusing it, and opening Ritmo from a notification.
- [ ] Dead keys (´ + a), mouse, double click, and that headings cannot be selected.
- [ ] Small window, full screen and long texts.
- [ ] Alerts when the data cannot be opened (Try Again / Quit) and when the draft cannot
      be saved while quitting.
- [ ] macOS 14: the declared minimum, but it has only run on 27.2.
- [ ] Date pickers with the keyboard, and the end moving along with the start.

## Known limitations

- Quick postponing is only to tomorrow; for another date, use Edit.
- "Reserve Time" has no button in Tasks nor in the priorities: it is in the Item menu (⌘B).
- One range of work hours per day, within the same date (no night shifts).
- Without work hours, appointments are shown but not subtracted from the available time.
- Events do not repeat. Routines can only be marked for today.
- The reminder of a routine follows the clock; if the app is not opened for four weeks after
  marking one early, that weekday stops being reminded until it is opened.
- "Start" for a task that is not the next action is in the Item menu (⌘L) and, for
  suggestions and tasks that need attention, also in a button.
- Sleeping less than three minutes during a session counts as active time.
- Finished sessions are stored but their history is not shown.
- A project has no order of its own for its tasks, and notes have no formatting.
- Search does not look at the original text of entries already made a task, appointment or
  note, only at the result.
- Status messages are not announced to VoiceOver.
- Interface only in English.

## Next: rest of M5

1. Versioned JSON export, and backup and restore that are proven to work.
2. Measured start-up, capture and lists of 1,000 items.
3. The manual checks above: they need a person and block labelling 0.1 and 0.2.
