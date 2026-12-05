#!/usr/bin/env bash
# A Windows or macOS runner's build of what its package holds: the release host. The network process is not
# built here, because its build.rs links the libcurl-impersonate tree engine/curl_impersonate.mjs builds on
# Linux only. The binary is checked as belonging to this revision, its engine role is started under this OS's
# sandbox, and it is copied to the directory $2; the result file is $1 (testing/ci/report.sh).
set -u
out="$1" dest="$2"
cd "$(dirname "$0")/../../host" || exit 2
. ../testing/ci/report.sh
report_open "$out" "$(uname -s) host build"
APICLIENT_REVISION="$(node ../engine/native_host.mjs --revision)" || exit 2
export APICLIENT_REVISION
exe=""
[ "${RUNNER_OS:-}" = "Windows" ] && exe=".exe"
mkdir -p "$dest"

step "toolchain" rustc -vV
step "build" cargo build --locked --release -p apiclient-host
step "copy" cp "target/release/apiclient-host$exe" "$dest/"
step "apiclient-host --version" bash -c '[ "$("$1" --version | tr -d "\r")" = "apiclient-host $2" ]' - \
  "$dest/apiclient-host$exe" "$APICLIENT_REVISION"
step "sandbox selftest" "$dest/apiclient-host$exe" --sandbox-selftest
report_close
