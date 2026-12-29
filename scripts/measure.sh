#!/bin/sh
# Times of the optimised app with 1,000 tasks, 1,000 entries, 1,000 notes and
# 1,000 appointments, in a temporary profile. Needs a graphical session.
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

cargo build --release --locked -p ritmo-macos --features smoke --target-dir target/measure
bin=target/measure/release/ritmo
work=$(mktemp -d "${TMPDIR:-/tmp}/ritmo-measure.XXXXXX")
data="$work/data"

run() {
    RITMO_STARTED_MS=$(perl -MTime::HiRes=time -e 'printf "%d", time * 1000') \
        "$bin" --data-dir "$data" --smoke measure "$work" > "$work/log" 2>&1 || true
    grep '^TIME\|^FAIL' "$work/log"
}

# Creates the schema. It fails at the search, which expects the records.
run > /dev/null || true
sqlite3 "$data/ritmo.sqlite3" "
CREATE TEMP TABLE n AS WITH RECURSIVE n(i) AS
    (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000) SELECT i,
    printf('%08x-0000-4000-8000-000000000000', i) AS id,
    (unixepoch() - i * 3600) * 1000000 AS at FROM n;
INSERT INTO tasks (id, title, details, state, created_at, updated_at, revision)
    SELECT id, 'Task ' || i, 'Señal', 'open', at, at, 1 FROM n;
INSERT INTO inbox_items (id, raw_text, state, created_at, updated_at, revision)
    SELECT id, 'Idea ' || i, 'pending', at, at, 1 FROM n;
INSERT INTO notes (id, body, archived, created_at, updated_at, revision)
    SELECT id, 'Note ' || i, 0, at, at, 1 FROM n;
INSERT INTO calendar_events
    (id, title, starts_at, ends_at, timezone, kind, details, archived,
     created_at, updated_at, revision)
    SELECT id, 'Appointment ' || i, at, at + 1800000000, 'Europe/Madrid', 'fixed', '', 0,
     at, at, 1 FROM n;"
for time in 1 2 3; do
    echo "== run $time"
    run
done
