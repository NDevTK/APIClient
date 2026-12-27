#!/bin/bash
# Installs the Chrome for Testing build of the followed Chromium, and current stable's where it is another version,
# world-readable, idempotently. The wire comparison reads the followed one; web-platform behaviour is measured in
# current stable (docs/spec/network-stack.md). A build of neither version, which this script put there before, is deleted.
#
# tools/chrome_roll.mjs --stable states both versions, the followed one from tools/followed_chromium.json. A driver
# runs Chrome as an unprivileged account (its sandbox stays on), which cannot traverse root's home where puppeteer
# installs, so each build goes under /opt with a+rX. The download is the official archive from Chrome for Testing's
# public bucket; TLS verification stays on.
#
# Usage: bash testing/chrome_for_testing_setup.sh
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
VERSIONS=$(node "$HERE/../tools/chrome_roll.mjs" --stable | awk '{print $2}' | sort -u)

install() {
  local ver=$1 dest="/opt/chrome-for-testing-$1" tmp got
  if [ ! -x "$dest/chrome" ]; then
    tmp=$(mktemp -d)
    curl -sSf -o "$tmp/chrome.zip" "https://storage.googleapis.com/chrome-for-testing-public/$ver/linux64/chrome-linux64.zip"
    unzip -q "$tmp/chrome.zip" -d "$tmp"
    mkdir -p "$dest"
    cp -r "$tmp/chrome-linux64/." "$dest/"
    rm -rf "$tmp"
  fi
  chmod -R a+rX "$dest"
  got=$("$dest/chrome" --version)
  case "$got" in
    *" $ver"*) echo "$dest/chrome is $got" ;;
    *) echo "REFUSING: $dest/chrome reports \`$got\`, not $ver" >&2; return 1 ;;
  esac
}
[ -n "$VERSIONS" ] || { echo "REFUSING: tools/chrome_roll.mjs --stable states no version" >&2; exit 1; }
for v in $VERSIONS; do install "$v"; done
for dest in /opt/chrome-for-testing-*; do
  grep -qxF "${dest#/opt/chrome-for-testing-}" <<<"$VERSIONS" && continue
  if pgrep -f "^$dest/" >/dev/null; then echo "$dest is running: it stays"; continue; fi
  echo "$dest is of neither version: deleted"
  rm -rf "$dest"
done
