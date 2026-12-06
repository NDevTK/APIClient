#!/usr/bin/env bash
# Measures the followed Chrome on this runner's OS: Chrome for Testing at engine/followed_chromium.json's
# fullVersion, from the project's public bucket, loads testing/fetch_metadata_site.mjs through
# testing/wire_capture.mjs on the session's display (Xvfb on Linux), and testing/followed_platform_row.mjs states
# this OS's platform row from the capture, and testing/dns_query_capture.mjs states the DNS queries it makes. The
# result file is $1 (testing/ci/report.sh); the capture is kept
# at $2 for the wire comparison.
set -u
out="$1" capture="$2"
cd "$(dirname "$0")/../.." || exit 2
. testing/ci/report.sh
report_open "$out" "followed Chrome on $(uname -s)"
# wire_capture.mjs's certificate names its subjectAltName with req -addext, which OpenSSL 1.1.1 and later take.
[ "${RUNNER_OS:-}" = macOS ] && PATH="$(brew --prefix openssl@3)/bin:$PATH"
mkdir -p "$(dirname "$capture")"
step "tools" bash -c 'openssl version && node --version'
cft="${RUNNER_TEMP:-$(mktemp -d)}/chrome-for-testing"
step "chrome for testing" bash -c 'testing/ci/chrome_for_testing.sh "$1" > "$1.path" && cat "$1.path"' - "$cft"
chrome="$(cat "$cft.path")"
step "capture" node testing/wire_capture.mjs --chrome "$chrome" "$capture" 48460 --site testing/fetch_metadata_site.mjs
step "platform row" node testing/followed_platform_row.mjs "$capture"
# The DNS queries Chrome makes on this runner's own resolver configuration: whether its built-in client runs and
# asks HTTPS (type 65) records, for a host without one and two that publish one (ALPN, and an ECH config).
step "dns queries" node testing/dns_query_capture.mjs --chrome "$chrome" https://example.com/ \
  https://cloudflare.com/ https://crypto.cloudflare.com/
report_close
