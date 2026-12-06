#!/usr/bin/env bash
# Downloads Chrome for Testing at engine/followed_chromium.json's fullVersion for this runner's OS from the
# project's public bucket into the directory $1, and prints the path of its browser binary.
set -eu
dir="$1"
cd "$(dirname "$0")/../.."
ver="$(node -p 'require("./engine/followed_chromium.json").fullVersion')"
case "${RUNNER_OS:-$(uname -s)}" in
  Linux) plat=linux64 bin=chrome-linux64/chrome ;;
  Windows) plat=win64 bin=chrome-win64/chrome.exe ;;
  macOS|Darwin) plat=mac-arm64 bin="chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing" ;;
  *) echo "no Chrome for Testing platform for this OS" >&2; exit 2 ;;
esac
mkdir -p "$dir"
curl -sSfL -o "$dir/c.zip" "https://storage.googleapis.com/chrome-for-testing-public/$ver/$plat/chrome-$plat.zip" >&2
unzip -q -o "$dir/c.zip" -d "$dir" >&2
test -x "$dir/$bin"
echo "$dir/$bin"
