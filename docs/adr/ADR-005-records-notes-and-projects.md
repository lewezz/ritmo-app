# ADR-005 — Records, notes and projects

Date: 2026-12-29 · Status: accepted

**One generic record.** Appointments, notes and projects share `Record<Id, Content>`:
identity, dates, revision and reversible archiving. The port has one trait per kind of
storage, `Records<Id, Content>`, and SQLite implements it once; each content only says its
table and columns. Tasks and inbox entries keep their own types because they have states of
their own. A new kind of record needs a content type, a table and its form, and gets
editing, conflicts, archiving and undo.

**Notes** are plain text, kept exactly as typed. Only the text is required. Making a note
from the inbox asks nothing, because the captured text is already the note.

**Projects** are optional and a task belongs to one at most. Their next step is worked out
from their tasks (available, by deadline, then age) and never invented: without one, the
list says so. Completing or archiving a project does not touch its tasks.

**On hold** means that its tasks are not suggested. Their deadlines are still shown, since
pausing a project does not cancel an obligation.
