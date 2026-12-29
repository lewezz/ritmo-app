CREATE TABLE focus_sessions (
    id              TEXT PRIMARY KEY NOT NULL,
    -- Undoing a conversion removes its task, but not the time worked on it.
    task_id         TEXT REFERENCES tasks (id) ON DELETE SET NULL,
    planned_minutes INTEGER,
    state           TEXT NOT NULL
        CHECK (state IN ('running', 'paused', 'interrupted', 'ended')),
    active_seconds  INTEGER NOT NULL CHECK (active_seconds >= 0),
    started_at      INTEGER NOT NULL,
    last_seen_at    INTEGER NOT NULL,
    ended_at        INTEGER,
    revision        INTEGER NOT NULL CHECK (revision >= 1),
    CHECK ((state = 'ended') = (ended_at IS NOT NULL))
) STRICT;

-- One thing at a time.
CREATE UNIQUE INDEX one_unfinished_session ON focus_sessions ((1)) WHERE state <> 'ended';
CREATE INDEX focus_sessions_by_task ON focus_sessions (task_id);
