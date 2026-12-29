#!/bin/sh
# Drives the real window against a temporary profile. Needs a graphical session.
# Usage: scripts/smoke.sh [FOLDER FOR THE PICTURES]
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

# Separate target folder: the release binary never contains the smoke code.
cargo build --locked -p ritmo-macos --features smoke --target-dir target/smoke
# From a bundle, so that language and defaults are those of a real app, under
# another identifier so that the preferences of the user are not touched.
app=target/smoke/RitmoSmoke.app
mkdir -p "$app/Contents/MacOS"
cp target/smoke/debug/ritmo "$app/Contents/MacOS/ritmo.new"
mv -f "$app/Contents/MacOS/ritmo.new" "$app/Contents/MacOS/ritmo"
sed -e 's/__VERSION__/0/' -e 's/com.example.ritmo/com.example.ritmo.smoke/' \
    apps/macos/resources/Info.plist > "$app/Contents/Info.plist"
codesign --force --sign - "$app" 2>/dev/null
bin="$app/Contents/MacOS/ritmo"

work=$(mktemp -d "${TMPDIR:-/tmp}/ritmo-smoke.XXXXXX")
out=${1:-$work/pictures}
mkdir -p "$out"
data="$work/data"
db="$data/ritmo.sqlite3"
pid=
# The system would keep the reminders of the test, so they are always removed.
finish() {
    [ -z "$pid" ] || kill "$pid" 2>/dev/null || true
    "$bin" --data-dir "$work/clean" --smoke clean "$out" > /dev/null 2>&1 &
    cleaner=$!
    sleep 3
    kill "$cleaner" 2>/dev/null || true
}
trap finish EXIT

# Runs one phase that must quit by itself with success within 30 seconds.
phase() {
    "$bin" --data-dir "$data" --smoke "$1" "$out" &
    pid=$!
    tries=0
    while kill -0 "$pid" 2>/dev/null; do
        tries=$((tries + 1))
        if [ "$tries" -gt 300 ]; then
            echo "FAIL phase $1 did not quit"
            exit 1
        fi
        sleep 0.1
    done
    wait "$pid"
    pid=
}

echo "== write, then kill -9"
"$bin" --data-dir "$data" --smoke write "$out" > "$work/write.log" 2>&1 &
pid=$!
tries=0
until grep -q 'SMOKE READY' "$work/write.log"; do
    tries=$((tries + 1))
    if ! kill -0 "$pid" 2>/dev/null || [ "$tries" -gt 300 ]; then
        cat "$work/write.log"
        exit 1
    fi
    sleep 0.1
done
kill -9 "$pid"
wait "$pid" 2>/dev/null || true
pid=
cat "$work/write.log"

echo "== read after the kill, then quit normally"
phase read

echo "== a reminder arrives while the app is closed"
phase remind
sleep 7
phase delivered

echo "== failing storage"
sqlite3 "$db" "CREATE TRIGGER fail BEFORE INSERT ON inbox_items
    BEGIN SELECT RAISE(ABORT, 'simulated'); END;"
before=$(sqlite3 "$db" 'SELECT count(*) FROM inbox_items')
phase fail
[ "$(sqlite3 "$db" 'SELECT count(*) FROM inbox_items')" = "$before" ]
[ "$(sqlite3 "$db" 'PRAGMA integrity_check')" = ok ]
[ "$(stat -f %Lp "$data")" = 700 ]

skipped=$(grep -c '^SKIP' "$work/write.log" || true)
echo "SMOKE PASSED, $skipped keyboard steps skipped. Pictures: $out"
