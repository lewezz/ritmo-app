ALTER TABLE tasks ADD COLUMN important INTEGER NOT NULL DEFAULT 0 CHECK (important IN (0, 1));
ALTER TABLE tasks ADD COLUMN not_before_date TEXT;
ALTER TABLE tasks ADD COLUMN not_before_timezone TEXT
    CHECK ((not_before_date IS NULL) = (not_before_timezone IS NULL));
-- While it is set, the task is waiting. There is no separate state to keep in step.
ALTER TABLE tasks ADD COLUMN waiting_for TEXT CHECK (trim(waiting_for) <> '');

CREATE TABLE daily_plans (
    local_date       TEXT PRIMARY KEY NOT NULL,
    timezone         TEXT NOT NULL,
    mode             TEXT NOT NULL CHECK (mode IN ('normal', 'minimal')),
    capacity_minutes INTEGER NOT NULL CHECK (capacity_minutes BETWEEN 0 AND 1440),
    updated_at       INTEGER NOT NULL,
    revision         INTEGER NOT NULL CHECK (revision >= 1)
) STRICT;

CREATE TABLE daily_plan_items (
    local_date TEXT NOT NULL REFERENCES daily_plans (local_date) ON DELETE RESTRICT,
    task_id    TEXT NOT NULL REFERENCES tasks (id) ON DELETE RESTRICT,
    position   INTEGER NOT NULL,
    state      TEXT NOT NULL CHECK (state IN ('selected', 'done', 'removed')),
    manual     INTEGER NOT NULL CHECK (manual IN (0, 1)),
    PRIMARY KEY (local_date, task_id),
    UNIQUE (local_date, position)
) STRICT;

CREATE INDEX daily_plan_items_by_task ON daily_plan_items (task_id);
