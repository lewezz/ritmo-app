# ADR-004 — Agenda, work hours and clock changes

Date: 2026-12-29 · Status: accepted

**Events.** `CalendarEvent` is either `Fixed` (an appointment) or `Planned` (time reserved,
usually for a task). Overlaps are allowed and shown. Events are archived, never deleted;
only undoing a conversion removes the derived one. Their zone is where they were written;
the instants do not depend on it.

**Clock changes.** One rule, `local_instant`: a repeated time is the first one; a skipped
time moves forward by what was skipped (02:30 becomes 03:30). Days are the span between two
local midnights, so they can last 23 or 25 hours.

**Work hours.** Optional, one range per plan, stored as wall clock minutes; the next days
start with those of the last plan. Nobody's hours are assumed:

- With them, the budget is 80% of the smaller of the declared time and the free time left
  in them. Overlapping appointments are subtracted once.
- Without them, the declared time is the budget. The card says how many minutes of agenda
  are not subtracted.
- A task needs one free gap where it fits whole. If there is none, it is reported, not
  split. The proposed time is informative: nothing is added to the agenda by itself.

**Blocks are not counted twice.** The block of a task in the plan is not subtracted, since
the task already counts with its duration. If the task is not in the plan, its block is time
taken. If it is finished, the time is free again.

**Deadlines with a time** (`Due`) are instants: overdue from that moment, "soon" within
48 hours. Those of a whole date still end with it, in their own zone.

**Clock.** While open, the app looks at the time every minute and only redraws if something
changed.
