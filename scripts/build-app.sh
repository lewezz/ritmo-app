#!/bin/sh
# Builds dist/Ritmo.app in release mode, signed ad hoc for local use only.
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

# Without this the binary has the folders, and so the user name, of whoever
# builds it, and it is different in each folder. Separated by U+001F, because a
# folder can have spaces.
sep=$(printf '\037')
CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
CARGO_ENCODED_RUSTFLAGS="$CARGO_ENCODED_RUSTFLAGS$sep--remap-path-prefix=$(rustc --print sysroot)=/rust"
CARGO_ENCODED_RUSTFLAGS="$CARGO_ENCODED_RUSTFLAGS$sep--remap-path-prefix=$PWD=/ritmo"
# The debug map is stripped later anyway, but the linker counts its paths in the
# identifier of the binary.
CARGO_ENCODED_RUSTFLAGS="$CARGO_ENCODED_RUSTFLAGS$sep-Clink-arg=-Wl,-S"
export CARGO_ENCODED_RUSTFLAGS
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
