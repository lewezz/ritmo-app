CREATE TABLE projects (
    id         TEXT PRIMARY KEY NOT NULL,
    title      TEXT NOT NULL CHECK (trim(title) <> ''),
    outcome    TEXT,
    state      TEXT NOT NULL CHECK (state IN ('active', 'on_hold', 'completed')),
    archived   INTEGER NOT NULL CHECK (archived IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    revision   INTEGER NOT NULL CHECK (revision >= 1)
) STRICT;

CREATE TABLE notes (
    id         TEXT PRIMARY KEY NOT NULL,
    title      TEXT CHECK (trim(title) <> ''),
    body       TEXT NOT NULL,
    project_id TEXT REFERENCES projects (id) ON DELETE RESTRICT,
    archived   INTEGER NOT NULL CHECK (archived IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    revision   INTEGER NOT NULL CHECK (revision >= 1)
) STRICT;

CREATE INDEX notes_by_project ON notes (project_id);

ALTER TABLE tasks ADD COLUMN project_id TEXT REFERENCES projects (id) ON DELETE RESTRICT;
CREATE INDEX tasks_by_project ON tasks (project_id);

-- Copied again, as in 0003, so that an entry can also become a note.
CREATE TABLE inbox_items_new (
    id          TEXT PRIMARY KEY NOT NULL,
    raw_text    TEXT NOT NULL,
    state       TEXT NOT NULL CHECK (state IN ('pending', 'processed', 'archived')),
    task_id     TEXT UNIQUE REFERENCES tasks (id) ON DELETE RESTRICT,
    event_id    TEXT UNIQUE REFERENCES calendar_events (id) ON DELETE RESTRICT,
    note_id     TEXT UNIQUE REFERENCES notes (id) ON DELETE RESTRICT,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    revision    INTEGER NOT NULL CHECK (revision >= 1),
    CHECK ((state = 'processed')
        = ((task_id IS NOT NULL) + (event_id IS NOT NULL) + (note_id IS NOT NULL))),
    CHECK ((task_id IS NOT NULL) + (event_id IS NOT NULL) + (note_id IS NOT NULL) <= 1)
) STRICT;

INSERT INTO inbox_items_new
        (id, raw_text, state, task_id, event_id, created_at, updated_at, revision)
    SELECT id, raw_text, state, task_id, event_id, created_at, updated_at, revision
    FROM inbox_items;
DROP TABLE inbox_items;
ALTER TABLE inbox_items_new RENAME TO inbox_items;
