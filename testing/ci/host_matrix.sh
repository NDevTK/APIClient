#!/usr/bin/env bash
# The native host's portability matrix on one runner: each step's command, exit status and output tail, written
# to the result file named by $1 (testing/ci/report.sh); the job's own status is the count of red steps. The
# network process is excluded because its build.rs links the libcurl-impersonate tree
# engine/curl_impersonate.mjs builds on Linux only.
set -u
out="$1"
cd "$(dirname "$0")/../../host" || exit 2
# The source revision every member's build script names its artifacts by (host/build_revision.rs).
APICLIENT_REVISION="$(node ../engine/native_host.mjs --revision)" || exit 2
export APICLIENT_REVISION
. "../testing/ci/report.sh"
report_open "$out" "host matrix"

PROFILE=(--locked --profile host-dev)
EXCLUDE=(--workspace --exclude apiclient-net-process)
step "toolchain" rustc -vV
step "fmt" cargo fmt --check
step "clippy" cargo clippy "${PROFILE[@]}" "${EXCLUDE[@]}" --all-targets -- -D warnings
# A Linux runner that restricts unprivileged user namespaces gets the AppArmor profile a person's install
# would carry (host/sandbox/apparmor), for this build tree's binaries, before anything starts a sandbox.
if [ "$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = "1" ]; then
  step "apparmor profile" sudo bash sandbox/apparmor/install.sh "$PWD/target/host-dev/**"
fi
step "test" cargo test "${PROFILE[@]}" "${EXCLUDE[@]}" --no-fail-fast
step "sandbox probe" cargo run "${PROFILE[@]}" -p apiclient-sandbox --example sandbox_probe

report_close
