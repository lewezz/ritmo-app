-- The whole database as one JSON document. This is a published format: a
-- change that breaks its readers needs another `version`.
-- `json()` because a list that comes from a subquery is plain text for SQLite.
-- One statement, so that everything belongs to the same moment.
SELECT json_pretty(json_object(
    'format', 'ritmo-export',
    'version', 1,
    'exported_at', ?1,
    'instants', 'microseconds since 1970-01-01T00:00:00Z',
    'tasks', json((SELECT json_group_array(json_object(
        'id', id, 'title', title, 'next_action', next_action, 'details', details,
        'state', state, 'completed_at', completed_at, 'estimate_minutes', estimate_minutes,
        'due_date', due_date, 'due_time', due_time, 'due_timezone', due_timezone,
        'important', json(iif(important, 'true', 'false')),
        'not_before_date', not_before_date, 'not_before_timezone', not_before_timezone,
        'waiting_for', waiting_for, 'project_id', project_id, 'remind_at', remind_at,
        'created_at', created_at, 'updated_at', updated_at, 'revision', revision
    ) ORDER BY created_at, id) FROM tasks)),
    'projects', json((SELECT json_group_array(json_object(
        'id', id, 'title', title, 'outcome', outcome, 'state', state,
        'archived', json(iif(archived, 'true', 'false')),
        'created_at', created_at, 'updated_at', updated_at, 'revision', revision
    ) ORDER BY created_at, id) FROM projects)),
    'notes', json((SELECT json_group_array(json_object(
        'id', id, 'title', title, 'body', body, 'project_id', project_id,
        'archived', json(iif(archived, 'true', 'false')),
        'created_at', created_at, 'updated_at', updated_at, 'revision', revision
    ) ORDER BY created_at, id) FROM notes)),
    'inbox_items', json((SELECT json_group_array(json_object(
        'id', id, 'raw_text', raw_text, 'state', state,
        'task_id', task_id, 'event_id', event_id, 'note_id', note_id,
        'created_at', created_at, 'updated_at', updated_at, 'revision', revision
    ) ORDER BY created_at, id) FROM inbox_items)),
    'calendar_events', json((SELECT json_group_array(json_object(
        'id', id, 'title', title, 'starts_at', starts_at, 'ends_at', ends_at,
        'timezone', timezone, 'kind', kind, 'task_id', task_id, 'details', details,
        'remind_minutes', remind_minutes, 'repeat_days', repeat_days,
        'repeat_until', repeat_until, 'skipped_dates', skipped_dates,
        'archived', json(iif(archived, 'true', 'false')),
        'created_at', created_at, 'updated_at', updated_at, 'revision', revision
    ) ORDER BY starts_at, id) FROM calendar_events)),
    'routines', json((SELECT json_group_array(json_object(
        'id', id, 'cue_text', cue_text, 'action_text', action_text,
        'minimum_text', minimum_text, 'weekdays', weekdays, 'local_time', local_time,
        'remind', json(iif(remind, 'true', 'false')),
        'active', json(iif(active, 'true', 'false')),
        'archived', json(iif(archived, 'true', 'false')),
        'created_at', created_at, 'updated_at', updated_at, 'revision', revision
    ) ORDER BY created_at, id) FROM routines)),
    'routine_records', json((SELECT json_group_array(json_object(
        'routine_id', routine_id, 'local_date', local_date, 'state', state,
        'recorded_at', recorded_at
    ) ORDER BY local_date, routine_id) FROM routine_records)),
    'daily_plans', json((SELECT json_group_array(json_object(
        'local_date', local_date, 'timezone', timezone, 'mode', mode,
        'capacity_minutes', capacity_minutes, 'work_start', work_start, 'work_end', work_end,
        'updated_at', updated_at, 'revision', revision
    ) ORDER BY local_date) FROM daily_plans)),
    'daily_plan_items', json((SELECT json_group_array(json_object(
        'local_date', local_date, 'task_id', task_id, 'position', position, 'state', state,
        'manual', json(iif(manual, 'true', 'false'))
    ) ORDER BY local_date, position) FROM daily_plan_items)),
    'focus_sessions', json((SELECT json_group_array(json_object(
        'id', id, 'task_id', task_id, 'planned_minutes', planned_minutes, 'state', state,
        'active_seconds', active_seconds, 'started_at', started_at,
        'last_seen_at', last_seen_at, 'ended_at', ended_at, 'revision', revision
    ) ORDER BY started_at, id) FROM focus_sessions)),
    'settings', json((SELECT json_group_array(json_object('key', key, 'value', value) ORDER BY key)
        FROM settings))
))
