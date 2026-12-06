#!/usr/bin/env bash
# Measures the followed Chrome on this runner's OS: Chrome for Testing at engine/followed_chromium.json's
# fullVersion, from the project's public bucket, loads testing/fetch_metadata_site.mjs through
# testing/wire_capture.mjs on the session's display (Xvfb on Linux), and testing/followed_platform_row.mjs states
# this OS's platform row from the capture. The result file is $1 (testing/ci/report.sh); the capture is kept
# at $2 for the wire comparison.
set -u
out="$1" capture="$2"
cd "$(dirname "$0")/../.." || exit 2
. testing/ci/report.sh
report_open "$out" "followed Chrome on $(uname -s)"
ver="$(node -p 'require("./engine/followed_chromium.json").fullVersion')"
case "${RUNNER_OS:-}" in
  Linux) plat=linux64 bin=chrome-linux64/chrome ;;
  Windows) plat=win64 bin=chrome-win64/chrome.exe ;;
  # wire_capture.mjs's certificate names its subjectAltName with req -addext, which OpenSSL 1.1.1 and later take.
  macOS) plat=mac-arm64 bin="chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"
         PATH="$(brew --prefix openssl@3)/bin:$PATH" ;;
  *) echo "no Chrome for Testing platform for runner OS ${RUNNER_OS:-unset}" >&2; exit 2 ;;
esac
work="${RUNNER_TEMP:-$(mktemp -d)}/chrome-for-testing"
mkdir -p "$work" "$(dirname "$capture")"
step "tools" bash -c 'openssl version && node --version'
step "chrome for testing $ver $plat" bash -c 'curl -sSfL -o "$1/c.zip" \
  "https://storage.googleapis.com/chrome-for-testing-public/$2/$3/chrome-$3.zip" && unzip -q -o "$1/c.zip" -d "$1" \
  && test -x "$1/$4"' - "$work" "$ver" "$plat" "$bin"
step "capture" node testing/wire_capture.mjs --chrome "$work/$bin" "$capture" 48460 --site testing/fetch_metadata_site.mjs
step "platform row" node testing/followed_platform_row.mjs "$capture"
report_close
