# Ritmo status

Updated: 2026-12-29

| Phase | Status |
|---|---|
| M0 — technical proof | Implemented. **Manual check** of VoiceOver and focus pending |
| M1 — vertical flow | Implemented; criteria verified by automatic tests |
| M2 — planner and Today | Implemented; criteria verified by automatic tests |
| M3 — agenda and 0.1 | Implemented; criteria verified by automatic tests |

Not labelled 0.1: M0 still needs its manual check, and nobody has tested the app by hand.

## Environment

macOS 27.2.1 (26B131), arm64, Command Line Tools with SDK 27.2, Xcode not used.
rustc/cargo 1.101.0 installed with rustup, minimal profile. Declared MSRV 1.89 (required
by `rusqlite` and `uuid`), not tested.

## Verified

`scripts/check.sh`, all green: format, 91 tests, clippy with `-D warnings`, release
bundle signed ad hoc and smoke test.

- **Domain (40):** rules, ranking, capacity, work hours, overlapping appointments,
  midnight, clock changes (also at midnight), tasks that only fit in pieces, blocks that
  are not counted twice, and deadlines with a time.
- **Presentation and forms (22).**
- **Temporary SQLite (29):** migration from the first schema, reopening, atomicity with a
  simulated failure, undo, conflicts, damaged file, conversion to appointment and back,
  and a whole day reopening the app between steps.
- **Smoke:** real window with key events and menus, from an `.app`: capture, conversion,
  plan, work hours, time block, appointments with an overlap, moving through dates,
  `kill -9` and persistence, draft, failing storage, dark mode and normal quit.
- **Offline:** the whole smoke flow also passes with the network denied by `sandbox-exec`, and the
  release app opens no sockets. The release app upgrades a database of the previous
  version without losing records.

## Not verified (needs a person)

The session could not capture the screen nor control other apps. The smoke test runs
inside the process and does not replace this:

- [ ] VoiceOver: capture field, lists, Today card and forms.
- [ ] Keyboard-only use, tab order and visible focus.
- [ ] Look on screen. In the smoke pictures the sidebar selection is black; it seems an
      effect of drawing it off screen.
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
- Events do not repeat and there are no reminders (M4).
- The "Start" button of the card will come with focus mode (M4).
- Status messages are not announced to VoiceOver.
- Interface only in English.

## Next: M4

1. Notes and simple projects, linking tasks; inbox to note.
2. If-then routines and local reminders with UserNotifications.
3. Focus mode and short weekly review.
