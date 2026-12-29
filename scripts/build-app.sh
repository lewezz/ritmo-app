#!/bin/sh
# Builds dist/Ritmo.app in release mode, signed ad hoc for local use only.
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

cargo build --release --locked -p ritmo-macos
version=$(cargo pkgid --locked -p ritmo-macos | sed 's/.*[#@]//')

app=dist/Ritmo.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# A new file, not an overwrite: macOS caches the signature of a running binary.
cp target/release/ritmo "$app/Contents/MacOS/ritmo.new"
mv -f "$app/Contents/MacOS/ritmo.new" "$app/Contents/MacOS/ritmo"
sed "s/__VERSION__/$version/" apps/macos/resources/Info.plist > "$app/Contents/Info.plist"
plutil -lint -s "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
echo "$app $version"
