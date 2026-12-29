#!/bin/sh
# Every check an increment must pass. The independent ones run in parallel.
set -u
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
logs=$(mktemp -d "${TMPDIR:-/tmp}/ritmo-check.XXXXXX")

cargo fmt --all -- --check > "$logs/fmt" 2>&1 & fmt=$!
cargo test --workspace --locked > "$logs/test" 2>&1 & test=$!
# Separate target folders: cargo locks each one while it builds.
cargo clippy --workspace --all-targets --locked --target-dir target/clippy \
    -- -D warnings > "$logs/clippy" 2>&1 & clippy=$!
cargo clippy -p ritmo-macos --all-targets --locked --features smoke \
    --target-dir target/clippy-smoke -- -D warnings > "$logs/clippy-smoke" 2>&1 & clippy_smoke=$!
scripts/build-app.sh > "$logs/bundle" 2>&1 & bundle=$!
scripts/smoke.sh "$@" > "$logs/smoke" 2>&1 & smoke=$!

failed=0
report() {
    if wait "$2"; then
        echo "ok   $1"
    else
        echo "FAIL $1"
        cat "$logs/$1"
        failed=1
    fi
}
report fmt "$fmt"
report test "$test"
report clippy "$clippy"
report clippy-smoke "$clippy_smoke"
report bundle "$bundle"
report smoke "$smoke"
grep '^test result' "$logs/test"
grep '^SMOKE PASSED\|^SKIP' "$logs/smoke"
exit "$failed"
