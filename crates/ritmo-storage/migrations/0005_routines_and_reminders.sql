CREATE TABLE routines (
    id           TEXT PRIMARY KEY NOT NULL,
    cue_text     TEXT NOT NULL CHECK (trim(cue_text) <> ''),
    action_text  TEXT NOT NULL CHECK (trim(action_text) <> ''),
    minimum_text TEXT,
    -- Monday is the lowest bit.
    weekdays     INTEGER NOT NULL CHECK (weekdays BETWEEN 1 AND 127),
    -- Of the wall clock, without a zone.
    local_time   TEXT,
    remind       INTEGER NOT NULL CHECK (remind IN (0, 1)),
    active       INTEGER NOT NULL CHECK (active IN (0, 1)),
    archived     INTEGER NOT NULL CHECK (archived IN (0, 1)),
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL,
    revision     INTEGER NOT NULL CHECK (revision >= 1)
) STRICT;

-- Only what the user says. A date without a row means nothing.
CREATE TABLE routine_records (
    routine_id  TEXT NOT NULL REFERENCES routines (id) ON DELETE RESTRICT,
    local_date  TEXT NOT NULL,
    state       TEXT NOT NULL CHECK (state IN ('done', 'skipped')),
    recorded_at INTEGER NOT NULL,
    PRIMARY KEY (routine_id, local_date)
) STRICT;

CREATE INDEX routine_records_by_date ON routine_records (local_date);

ALTER TABLE tasks ADD COLUMN remind_at INTEGER;
ALTER TABLE calendar_events ADD COLUMN remind_minutes INTEGER
    CHECK (remind_minutes BETWEEN 0 AND 65535);
