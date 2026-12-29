-- Wall clock time as HH:MM:SS. Without it, the deadline is the end of the date.
ALTER TABLE tasks ADD COLUMN due_time TEXT CHECK (due_time IS NULL OR due_date IS NOT NULL);

-- Minutes of the wall clock; 1440 is the midnight at the end of the date.
ALTER TABLE daily_plans ADD COLUMN work_start INTEGER;
ALTER TABLE daily_plans ADD COLUMN work_end INTEGER CHECK (
    (work_start IS NULL) = (work_end IS NULL)
    AND (work_start IS NULL OR (0 <= work_start AND work_start < work_end AND work_end <= 1440))
);

CREATE TABLE calendar_events (
    id         TEXT PRIMARY KEY NOT NULL,
    title      TEXT NOT NULL CHECK (trim(title) <> ''),
    starts_at  INTEGER NOT NULL,
    ends_at    INTEGER NOT NULL,
    timezone   TEXT NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('fixed', 'planned')),
    task_id    TEXT REFERENCES tasks (id) ON DELETE RESTRICT,
    details    TEXT NOT NULL,
    archived   INTEGER NOT NULL CHECK (archived IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    revision   INTEGER NOT NULL CHECK (revision >= 1),
    CHECK (starts_at < ends_at),
    CHECK (kind = 'planned' OR task_id IS NULL)
) STRICT;

CREATE INDEX calendar_events_by_task ON calendar_events (task_id);

-- SQLite cannot change a CHECK, so the inbox is copied to a table where an
-- entry can also become an appointment. Nothing references this table.
CREATE TABLE inbox_items_new (
    id          TEXT PRIMARY KEY NOT NULL,
    raw_text    TEXT NOT NULL,
    state       TEXT NOT NULL CHECK (state IN ('pending', 'processed', 'archived')),
    task_id     TEXT UNIQUE REFERENCES tasks (id) ON DELETE RESTRICT,
    event_id    TEXT UNIQUE REFERENCES calendar_events (id) ON DELETE RESTRICT,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    revision    INTEGER NOT NULL CHECK (revision >= 1),
    CHECK ((state = 'processed') = ((task_id IS NOT NULL) + (event_id IS NOT NULL) = 1)),
    CHECK (state = 'processed' OR (task_id IS NULL AND event_id IS NULL))
) STRICT;

INSERT INTO inbox_items_new (id, raw_text, state, task_id, created_at, updated_at, revision)
    SELECT id, raw_text, state, task_id, created_at, updated_at, revision FROM inbox_items;
DROP TABLE inbox_items;
ALTER TABLE inbox_items_new RENAME TO inbox_items;
