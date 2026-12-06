#!/usr/bin/env bash
# A Windows or macOS runner's build of what its package holds: the release host and its network process, over
# the libcurl-impersonate tree engine/curl_impersonate.mjs builds with the tools .github/actions/curl-toolchain
# installs. The binaries are checked as belonging to this revision, the host's engine role is started under this
# OS's sandbox, and both are copied to the directory $2; the result file is $1 (testing/ci/report.sh).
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
step "curl-impersonate" node ../engine/curl_impersonate.mjs
curl_env="$(node ../engine/native_host.mjs --curl-env)" && eval "$curl_env"
step "build" cargo build --locked --release -p apiclient-host -p apiclient-net-process
# The shipped binaries' graph enables no probe control (host/sandbox/Cargo.toml's `probe` feature).
step "no probe feature" bash -c 't="$(cargo tree --locked -e features -p apiclient-host -p apiclient-net-process \
  -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"'
step "copy" cp "target/release/apiclient-host$exe" "target/release/apiclient-net-process$exe" "$dest/"
for b in apiclient-host apiclient-net-process; do
  step "$b --version" bash -c '[ "$("$1" --version | tr -d "\r")" = "$2 $3" ]' - "$dest/$b$exe" "$b" \
    "$APICLIENT_REVISION"
done
step "sandbox selftest" "$dest/apiclient-host$exe" --sandbox-selftest --net-process "$dest/apiclient-net-process$exe"
report_close
