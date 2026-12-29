# ADR-007 — Focus sessions and weekly review

Date: 2026-12-29 · Status: accepted

**A session is time set aside for one thing**, with or without a task and with an optional
planned time. One can be unfinished at most, which the database also guarantees.

**It never completes a task.** Reaching the planned time only says so, in the card and, if
allowed, with a notification. *Done* in the card is a separate decision of the user: it ends
the session and completes the task.

**Only known time is counted.** The app looks at the clock every minute and adds the time
since the last look. If more than three minutes passed (sleep) or the clock went back, the
session becomes *interrupted* and that time is not added. A session found running when the
app opens is interrupted too, whatever the gap. Quitting pauses it. Resuming is always a
decision of the user.

**What is hidden while focusing.** Suggestions, other priorities and routines. Overdue and
urgent tasks and the rest of today's agenda stay on screen. Other apps are not blocked.

**Durations** (10 to 90 minutes, 25 proposed) are product choices. `EVIDENCIA.md` has no
support for any of them, so the plain *Start* button has no timer.

**The review** is a section made from the data each time: inbox, due within 7 days, agenda,
projects without a next step, waiting tasks and routines. Rows have their usual actions.
*Finish Review* only stores the date, which is shown the next time. Nothing asks for a review
nor depends on it. Routines say how often they were done or skipped in 7 days, without
percentages nor goals.
