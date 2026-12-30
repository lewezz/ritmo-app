# ADR-009 — Appointments that repeat

Date: 2026-12-30 · Status: accepted

**Only three rules**: every day, every week, every two weeks, with an optional last date.
Complex recurrences are out of the plan. A monthly rule would need to decide what happens to
the 31st, so it waits until someone needs it.

**One row is the whole series.** The other dates are worked out for the range each screen,
the planner or the reminders ask for. Each one is the same event with its own time, so they
need no other code. The clock shows the same time when summer time starts or ends.

**A date can be skipped**, and undone. Editing changes the whole series, also what already
happened, and the form says so. To move just one date, skip it and create another appointment.

**The time reserved for a task does not repeat**: a task is done once. Routines are for what
is repeated without a fixed time.

**Reminders** are scheduled one by one for the next four weeks, within the limit of 60 for
everything. They are renewed whenever the app is open.
