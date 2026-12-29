# ADR-006 — Routines and local reminders

Date: 2026-12-29 · Status: accepted

**Routines** are "when X → Y", with an optional minimum for a bad day. The situation is text:
the app cannot detect it and the form says so. Only an optional time can be reminded.

**Saying nothing means nothing.** Only *done* or *skipped* is stored, per routine and local
date, and it can be changed, cleared or undone. There is no "missed" state, no count of
consecutive days and no task made from a routine, so an omitted one cannot pile up.

**Reminders are not stored.** `reminders()` is a pure function that works out the next ones
(60 at most) from tasks, events and routines. Each has a key that depends only on what it is
for (`task:<id>`, `event:<id>`, `routine:<id>:<day>`). The adapter sends the new or changed
ones to the system, which replaces those with the same key, and removes the pending ones
that are no longer wanted. That is why an edit cannot deliver twice, and why whatever
happened while the app was closed is put right when it opens.

- Tasks and events are instants, sent in UTC. Routines repeat weekly by the local clock,
  so they follow the user when travelling.
- A routine marked before its time is not reminded that day. That weekday is then scheduled
  one by one for four weeks, until the app looks at it again.

**Permission** is asked only after saving something that adds a reminder. If it is denied or
unanswered, everything else works the same, and Today and Routines say that reminders will
not arrive and where to allow them (Ritmo › Reminder Settings).

**Profiles.** With `--data-dir` there are no reminders: that profile shares the identifier of
the app and would replace the reminders of the real data. Without a bundle (`cargo run`)
there are none either, because the framework raises an exception.

**Privacy.** Titles are shown in the notification and kept by the system until delivered.
Nothing leaves the Mac. `UserNotifications` is linked without CoreLocation.

**Testing.** The smoke app has its own identifier and uses *provisional* permission, which
asks nobody and delivers silently. It removes its reminders at the end, also if it fails.
