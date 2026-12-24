#!/usr/bin/env bash
# The native host's portability matrix on one runner: each step's command, exit status and output tail, written
# to the result file named by $1 (testing/ci/report.sh); the job's own status is the count of red steps. With `sandbox`
# as $2, the steps that read the sandbox alone.
set -u
out="$1" part="${2:-all}"
cd "$(dirname "$0")/../../host" || exit 2
# The source revision every member's build script names its artifacts by (host/build_revision.rs).
APICLIENT_REVISION="$(node ../engine/native_host.mjs --revision)" || exit 2
export APICLIENT_REVISION
. "../testing/ci/report.sh"
report_open "$out" "host matrix"

PROFILE=(--locked --profile host-dev)
step "toolchain" rustc -vV
if [ "$part" = all ]; then
  step "fmt" cargo fmt --check
  step "clippy" cargo clippy "${PROFILE[@]}" --workspace --all-targets -- -D warnings
fi
# The sandbox probe and its controls, which only the probe feature builds (host/sandbox/Cargo.toml).
step "clippy (probe)" cargo clippy "${PROFILE[@]}" -p apiclient-sandbox --features probe --all-targets -- -D warnings
# A Linux runner that restricts unprivileged user namespaces gets the AppArmor profile a person's install
# would carry (host/sandbox/apparmor), for this build tree's binaries and the drivers the wire step installs
# (engine/native_host.mjs's native-drivers), before anything starts a sandbox.
if [ "$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = "1" ]; then
  step "apparmor profile" sudo bash sandbox/apparmor/install.sh \
    "$PWD/target/host-dev/** $(cd .. && pwd)/renderer_process/target/debug/** $(cd .. && pwd)/engine/host/out/native-drivers/*"
fi
[ "$part" = all ] && step "test" cargo test "${PROFILE[@]}" --workspace --no-fail-fast
step "sandbox probe" cargo run "${PROFILE[@]}" -p apiclient-sandbox --features probe --example sandbox_probe
# A program in an engine's place that tries what native code could.
step "hostile engine" cargo run "${PROFILE[@]}" -p apiclient-sandbox --example hostile_engine
# The Rust renderer in its sandbox on the pages of testing/findings, and stand-ins that break the conversation.
# Without --locked: the lock keeps every version from outside, and a crate of renderer/ that takes another one changes it.
step "renderer process" env -C ../renderer_process cargo test
# Engine processes that break the conversation with the zone, fill its memory or keep the person from quitting.
[ "$part" = sandbox ] && step "engine processes against the zone" \
  cargo test "${PROFILE[@]}" -p apiclient-engine --test engine_process_ends
# The network process's wire against the followed Chrome on this OS (testing/wire_native.mjs): Chrome for Testing
# navigates, the same requests are replayed through the sandboxed network process, and the two captures are
# compared. The capture's certificate takes OpenSSL 1.1.1 or later (Homebrew's on macOS).
if [ "$part" = all ]; then
  [ "${RUNNER_OS:-}" = macOS ] && PATH="$(brew --prefix openssl@3)/bin:$PATH"
  step "wire" bash -c 'chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
    && node ../testing/wire_native.mjs --chrome "$chrome"' - "${RUNNER_TEMP:-$(mktemp -d)}/cft"
fi

report_close
