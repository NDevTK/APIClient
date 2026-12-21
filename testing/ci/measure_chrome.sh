#!/usr/bin/env bash
# Measures Chrome on this runner's OS: Chrome for Testing at CHROME_VERSION, or at engine/followed_chromium.json's
# fullVersion where that is unset or empty, loads testing/fetch_metadata_site.mjs through testing/wire_capture.mjs on
# the session's display (Xvfb on Linux), testing/followed_platform_row.mjs states this OS's platform row from the
# capture, and testing/dns_query_capture.mjs states the DNS queries it makes. Another version than the followed one is
# a roll's next: the followed one is captured beside it and the two captures' differences are the roll's wire changes.
# The result file is $1 (testing/ci/report.sh); the capture is kept at $2 for the wire comparison.
set -u
out="$1" capture="$2"
cd "$(dirname "$0")/../.." || exit 2
. testing/ci/report.sh
followed="$(node -p 'require("./engine/followed_chromium.json").fullVersion')" || exit 2
version="${CHROME_VERSION:-$followed}"
report_open "$out" "Chrome $version on $(uname -s)"
# wire_capture.mjs's certificate names its subjectAltName with req -addext, which OpenSSL 1.1.1 and later take.
[ "${RUNNER_OS:-}" = macOS ] && PATH="$(brew --prefix openssl@3)/bin:$PATH"
mkdir -p "$(dirname "$capture")"
step "tools" bash -c 'openssl version && node --version'
# fetch <version>: its browser binary's path, at $cft.<version>.path.
cft="${RUNNER_TEMP:-$(mktemp -d)}/chrome-for-testing"
fetch() {
  step "chrome for testing $1" \
    bash -c 'testing/ci/chrome_for_testing.sh "$1.$2" "$2" > "$1.$2.path" && cat "$1.$2.path"' - "$cft" "$1"
}
fetch "$version"
chrome="$(cat "$cft.$version.path")"
step "capture" node testing/wire_capture.mjs --chrome "$chrome" "$capture" 48460 --site testing/fetch_metadata_site.mjs
step "platform row" node testing/followed_platform_row.mjs "$capture" "$version"
if [ "$version" != "$followed" ]; then
  # The bare endpoint's one page, whose requests come in one order, so the comparison pairs them by position.
  fetch "$followed"
  before="${capture%.jsonl}-page-$followed.jsonl" after="${capture%.jsonl}-page-$version.jsonl"
  step "page $followed" node testing/wire_capture.mjs --chrome "$(cat "$cft.$followed.path")" "$before" 48460
  step "page $version" node testing/wire_capture.mjs --chrome "$chrome" "$after" 48460
  step "wire changes, A $followed and B $version" node testing/wire_capture.mjs --compare "$before" "$after"
fi
# The DNS queries Chrome makes on this runner's own resolver configuration: whether its built-in client runs and
# asks HTTPS (type 65) records, for a host without one and two that publish one (ALPN, and an ECH config).
step "dns queries" node testing/dns_query_capture.mjs --chrome "$chrome" https://example.com/ \
  https://cloudflare.com/ https://crypto.cloudflare.com/
report_close
