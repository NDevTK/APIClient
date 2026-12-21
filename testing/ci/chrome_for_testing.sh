#!/usr/bin/env bash
# Downloads Chrome for Testing for this runner's OS from the project's public bucket into the directory $1, and
# prints the path of its browser binary. $2 is the version, engine/followed_chromium.json's fullVersion where it is
# absent or empty.
set -eu
dir="$1" ver="${2:-}"
cd "$(dirname "$0")/../.."
[ -n "$ver" ] || ver="$(node -p 'require("./engine/followed_chromium.json").fullVersion')"
# The archive is a zip. Windows runner images ship no unzip in Git Bash; Windows' own bsdtar
# (System32\tar.exe) extracts zip archives.
extract() { unzip -q -o "$1" -d "$2"; }
case "${RUNNER_OS:-$(uname -s)}" in
  Linux) plat=linux64 bin=chrome-linux64/chrome ;;
  Windows) plat=win64 bin=chrome-win64/chrome.exe
    extract() { "$(cygpath "$SYSTEMROOT")/System32/tar.exe" -xf "$1" -C "$2"; } ;;
  macOS|Darwin) plat=mac-arm64 bin="chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing" ;;
  *) echo "no Chrome for Testing platform for this OS" >&2; exit 2 ;;
esac
mkdir -p "$dir"
curl -sSfL -o "$dir/c.zip" "https://storage.googleapis.com/chrome-for-testing-public/$ver/$plat/chrome-$plat.zip" >&2
extract "$dir/c.zip" "$dir" >&2
test -x "$dir/$bin"
echo "$dir/$bin"
