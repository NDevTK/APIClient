#!/usr/bin/env bash
# The browser's portability matrix on one runner: each step's command, exit status and output tail, written
# to the result file named by $1 (testing/ci/report.sh); the job's own status is the count of red steps. With `sandbox`
# as $2, the steps that read the sandbox alone.
set -u
out="$1" part="${2:-all}"
cd "$(dirname "$0")/../.." || exit 2
. "testing/ci/report.sh"
report_open "$out" "host matrix"

step "toolchain" rustc -vV
if [ "$part" = all ]; then
  step "fmt" cargo fmt --all --check
  step "clippy" cargo clippy --locked --workspace --all-targets -- -D warnings
fi
# The sandbox probe and its controls, which only the probe feature builds (host/sandbox/Cargo.toml).
step "clippy (probe)" cargo clippy --locked -p apiclient-sandbox --features probe --all-targets -- -D warnings
# A Linux runner that restricts unprivileged user namespaces gets the AppArmor profile a person's install
# would carry (host/sandbox/apparmor), for this build tree's binaries and what tools/host_build.mjs installs,
# before anything starts a sandbox.
if [ "$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = "1" ]; then
  step "apparmor profile" sudo bash host/sandbox/apparmor/install.sh \
    "$PWD/target/debug/** $PWD/out/**"
fi
[ "$part" = all ] && step "test" cargo test --locked --workspace --no-fail-fast
# Two windows in the system's own loop, on Linux of an X server that has no screen.
# An array without anything in it is unknown to the bash of macOS.
display=(env)
[ "${RUNNER_OS:-}" = Linux ] && display=(xvfb-run -a -s "-screen 0 1280x800x24")
step "windows" "${display[@]}" cargo test --locked -p apiclient-window --test system
step "sandbox probe" cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
# The other process that reads a stranger's files, and the zone's side of it. Under `test` where all runs.
[ "$part" = all ] || step "font process" cargo test --locked -p apiclient-fonts --no-fail-fast
# The process that has the cookies, and the zone's side of it.
[ "$part" = all ] || step "cookie process" cargo test --locked -p apiclient-cookies --no-fail-fast
# The cryptography's vectors by the instructions of this runner's processor.
[ "$part" = all ] || step "crypto" cargo test --locked -p crypto --no-fail-fast
# A program in an engine's place that tries what native code could.
step "hostile engine" cargo run --locked -p apiclient-sandbox --example hostile_engine
step "read-only memory" cargo run --locked -p apiclient-sandbox --example read_only_memory
# The Rust renderer in its sandbox on the pages of testing/findings, and stand-ins that break the conversation.
[ "$part" = all ] || step "renderer process" bash -c 'cargo build --locked -p apiclient-host -p apiclient-net-process \
  && cargo test --locked -p apiclient-renderer-process'
# A page and the solver's work on it, each ended while the other goes on, in a window with no screen.
step "page alone" bash -c 'node tools/host_build.mjs dev && node testing/page_alone_native.mjs --host out/apiclient-host'
# The network process's wire against the followed Chrome on this OS (testing/wire_native.mjs): Chrome for Testing
# navigates, the same requests are replayed through the sandboxed network process, and the two captures are
# compared. The capture's certificate takes OpenSSL 1.1.1 or later (Homebrew's on macOS).
if [ "$part" = all ]; then
  [ "${RUNNER_OS:-}" = macOS ] && PATH="$(brew --prefix openssl@3)/bin:$PATH"
  step "wire" bash -c 'chrome="$(testing/ci/chrome_for_testing.sh "$1")" \
    && node testing/wire_native.mjs --chrome "$chrome"' - "${RUNNER_TEMP:-$(mktemp -d)}/cft"
fi

report_close
