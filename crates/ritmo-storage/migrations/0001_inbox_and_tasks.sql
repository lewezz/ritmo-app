-- Instants are UTC microseconds since the Unix epoch. Calendar dates are
-- ISO 8601 text plus an explicit IANA time zone.

CREATE TABLE tasks (
    id               TEXT PRIMARY KEY NOT NULL,
    title            TEXT NOT NULL CHECK (trim(title) <> ''),
    next_action      TEXT,
    details          TEXT NOT NULL,
    state            TEXT NOT NULL CHECK (state IN ('open', 'completed', 'archived')),
    completed_at     INTEGER,
    estimate_minutes INTEGER CHECK (estimate_minutes BETWEEN 1 AND 1440),
    due_date         TEXT,
    due_timezone     TEXT,
    created_at       INTEGER NOT NULL,
    updated_at       INTEGER NOT NULL,
    revision         INTEGER NOT NULL CHECK (revision >= 1),
    CHECK ((due_date IS NULL) = (due_timezone IS NULL)),
    CHECK (state <> 'open' OR completed_at IS NULL),
    CHECK (state <> 'completed' OR completed_at IS NOT NULL)
) STRICT;

CREATE TABLE inbox_items (
    id          TEXT PRIMARY KEY NOT NULL,
    raw_text    TEXT NOT NULL,
    state       TEXT NOT NULL CHECK (state IN ('pending', 'processed', 'archived')),
    -- One nullable reference per kind of target, so foreign keys can protect them.
    task_id     TEXT UNIQUE REFERENCES tasks (id) ON DELETE RESTRICT,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    revision    INTEGER NOT NULL CHECK (revision >= 1),
    CHECK ((state = 'processed') = (task_id IS NOT NULL))
) STRICT;

CREATE TABLE settings (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT;
