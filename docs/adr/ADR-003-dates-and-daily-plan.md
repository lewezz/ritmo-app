# ADR-003 — Scope, dates and daily plan

Date: 2026-12-28 · Status: accepted, extended by ADR-004

**Dates.** Instants are UTC microseconds. Calendar dates carry an IANA zone (`LocalDay`)
and are counted as dates, not as 24 h blocks.

**Tasks.** "Waiting" is not a state: a task waits while it says what is missing
(`waiting_for`). Postponing sets `not_before` and never touches the deadline.

**Plan.** One per local date. Each item is `selected`, `done` or `removed`.

- Nothing is stored until the user accepts the proposal or adds a task.
- What was added or moved by hand is kept when planning again; what was removed is not
  suggested again that day. Finishing the plan adds nothing by itself.
- Completing, postponing, archiving or leaving a task waiting updates task and plan in
  the same transaction. Reopening does not plan it again; undoing does restore the plan.
- The reason of each suggestion is recomputed, not stored.

**Product hypotheses, without specific scientific support:** 3 priorities (1 in a minimal
day), 20% reserve, 15 assumed minutes, 120 available minutes the first day (then, those
of the last plan), help to return after 3 dates without use.

**Ambiguity resolved.** The development plan asks to always show overdue tasks. If one is
already among the priorities or suggestions, it is not repeated under "need attention".
