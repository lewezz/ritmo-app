# ADR-002 — Persistence, boundaries and undo

Date: 2026-12-28 · Status: accepted

**Decision.** `rusqlite` 0.44.0 with bundled SQLite. Dependencies:
`macos -> storage -> app -> core`. One thread owns the connection, receives commands
and answers after the commit with the whole state.

- Numbered **migrations** in one transaction, with `user_version` and
  `application_id`. A foreign, damaged or newer file is rejected without touching it.
- WAL, `synchronous=FULL`, foreign keys and a 5 s busy timeout. Folder mode 0700.
- **Revision per record**: writing over an old version fails with `Conflict` instead of
  overwriting.
- **Undo** lives in memory for one session. It restores the record with its previous
  revision, so several actions can be undone in a row. If something changed later, it
  is refused.
- Undoing a capture or a new record **archives** it. Undoing a conversion **deletes the
  derived record**, only if it was not edited: the original text stays in the inbox,
  but what was added in the conversion form is lost.
- The inbox has one nullable foreign key per kind of target instead of
  `target_type/target_id`.
- The capture draft is saved when leaving the field, quitting or switching apps.
- `serde` is not used: SQLite writes the JSON of the export (ADR-008).
