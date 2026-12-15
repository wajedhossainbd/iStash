#!/bin/bash
# Packs Fingit's macOS files into dist/fingit-macos-<version>.tar.gz (version from Fingit's Android app) for iStash's "Phone unlock" setup, and prints the
# SHA-256 that goes into FINGIT_SHA256, and the name for TARBALL, in app/src-tauri/src/fingit.rs.
#
#   scripts/fingit-bundle.sh [path to the Fingit checkout]   (default ~/.claude-master/Projects/Development/Fingit)
#
# Upload the tarball (a new name for each version; keep older ones) and fingit-android.apk to the "fingit" release of wajedhossainbd/iStash. The layout matches the
# Fingit repository, so Fingit's own install-macos.sh / uninstall-macos.sh run from it unchanged.
set -euo pipefail
FINGIT="${1:-$HOME/.claude-master/Projects/Development/Fingit}"
HERE="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(sed -n 's/.*versionName = "\(.*\)".*/\1/p' "$FINGIT/android/app/build.gradle.kts")"
OUT="$HERE/dist/fingit-macos-$VERSION.tar.gz"

(cd "$FINGIT/macos" && swift build -c release)
"$FINGIT/scripts/build-macos-plugin.sh"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/scripts" "$STAGE/macos/.build/release" "$STAGE/macos/build" "$STAGE/macos/LaunchDaemon"
cp "$FINGIT/scripts/install-macos.sh" "$FINGIT/scripts/uninstall-macos.sh" "$STAGE/scripts/"
cp "$FINGIT/macos/.build/release/fingitd" "$FINGIT/macos/.build/release/fingit" "$STAGE/macos/.build/release/"
cp -R "$FINGIT/macos/build/FingitAuthPlugin.bundle" "$STAGE/macos/build/"
cp "$FINGIT/macos/LaunchDaemon/dev.fingit.daemon.plist" "$STAGE/macos/LaunchDaemon/"

mkdir -p "$HERE/dist"
COPYFILE_DISABLE=1 tar -czf "$OUT" -C "$STAGE" scripts macos
shasum -a 256 "$OUT"
