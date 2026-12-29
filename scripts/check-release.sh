#!/bin/sh
# Builds the app here and in a copy in another folder, and checks that both are
# identical, with nothing of this computer and only libraries of the system.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d "${TMPDIR:-/tmp}/ritmo release.XXXXXX")

git ls-files -z --cached --others --exclude-standard > "$work/files"
mkdir "$work/copy"
tar -cf - --null -T "$work/files" | tar -xf - -C "$work/copy"
scripts/build-app.sh > "$work/here.log" 2>&1 & here=$!
"$work/copy/scripts/build-app.sh" > "$work/copy.log" 2>&1 & copy=$!
wait "$here" || { cat "$work/here.log"; exit 1; }
wait "$copy" || { cat "$work/copy.log"; exit 1; }

app=dist/Ritmo.app
bin=$app/Contents/MacOS/ritmo
failed=0
check() {
    name=$1
    shift
    if "$@"; then echo "ok   $name"; else echo "FAIL $name"; failed=1; fi
}
no_folders() { ! grep -aqF -e "$HOME" -e "$PWD" -e "$work" "$bin"; }
minimum() { vtool -show-build "$bin" | grep -q 'minos 14\.0$'; }
only_system() {
    ! otool -L "$bin" | tail -n +2 | grep -qv '^[[:space:]]*\(/System/Library/\|/usr/lib/\)'
}
signed() { codesign --verify --strict "$app"; }
no_smoke() { ! grep -aqF 'SMOKE' "$bin"; }

check "identical in another folder" diff -r "$app" "$work/copy/$app"
check "no folders of this computer" no_folders
check "declares macOS 14.0" minimum
check "only libraries of the system" only_system
check "valid signature" signed
check "no test code" no_smoke
echo "architectures: $(lipo -archs "$bin")"
shasum -a 256 "$bin"
exit "$failed"
