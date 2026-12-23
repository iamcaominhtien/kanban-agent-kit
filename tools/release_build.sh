#!/usr/bin/env bash
# Builds kanban-kit and kanban-kit-app for one target, packs them and attaches the
# archive and its checksum to the release vVERSION (release.yml).
#
#   VERSION=1.2.3 bash tools/release_build.sh TARGET
set -euo pipefail

target="$1"
name="kanban-kit-v$VERSION-$target"
case "$target" in
  *windows*) archive="$name.zip" ;;
  *) archive="$name.tar.gz" ;;
esac
# a re-run must not replace what the release already holds: npm keeps the first build
there="$(gh release view "v$VERSION" --json assets -q '.assets[].name' | tr -d '\r')"
if grep -qxF "$archive" <<<"$there" && grep -qxF "$archive.sha256" <<<"$there"; then
  echo "$archive is in v$VERSION already: not built again"
  exit 0
fi
# the usage window is built with the CLI: both go in every archive (and so in the npm packages)
cargo build --release --locked -p kit-cli -p kit-app --target "$target"

mkdir "$name"
case "$target" in
  *windows*) bin=kanban-kit.exe; app=kanban-kit-app.exe; py=python ;;
  *) bin=kanban-kit; app=kanban-kit-app; py=python3 ;;
esac
cp "target/$target/release/$bin" "target/$target/release/$app" LICENSE README.md "$name/"

case "$target:$(uname -m)" in
  aarch64-apple-darwin:x86_64 | x86_64-apple-darwin:arm64)
    echo "::warning::$target is built on another processor: its binaries are not run before the release"
    ;;
  *)
    # the binary must report the version of the release
    test "$("$name/$bin" --version | tr -d '\r')" = "kanban-kit $VERSION"
    # the window binary must start here (no window opens; see tools/app_smoke.py)
    "$py" tools/app_smoke.py "$name/$app"
    ;;
esac

case "$target" in
  *windows*)
    7z a -tzip "$archive" "$name" >/dev/null
    sha256sum "$archive" > "$archive.sha256"
    ;;
  *)
    tar -czf "$archive" "$name"
    shasum -a 256 "$archive" > "$archive.sha256"
    ;;
esac
gh release upload "v$VERSION" "$archive" "$archive.sha256" --clobber
