#!/usr/bin/env bash
# What the sandbox of one runner's system refuses, tried by programs that nobody gets: each step's command, exit status and output tail go to
# the result file $1 (testing/ci/report.sh), and the status is the count of red steps. tests.yml runs it on Linux and Windows behind every test of the
# workspace, and packages.yml on macOS, where this is all of the tests that is run.
set -u
out="$1"
cd "$(dirname "$0")/../.." || exit 2
. "testing/ci/report.sh"
report_open "$out" "sandbox"

# The probe and its controls, which only the probe feature builds (host/sandbox/Cargo.toml).
step "clippy (probe)" cargo clippy --locked -p apiclient-sandbox --features probe --all-targets -- -D warnings
step "sandbox probe" cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
# A program in an engine's place that tries what native code could.
step "hostile engine" cargo run --locked -p apiclient-sandbox --example hostile_engine
step "read-only memory" cargo run --locked -p apiclient-sandbox --example read_only_memory
# Two windows in the system's own loop, on Linux of an X server that has no screen.
# An array without anything in it is unknown to the bash of macOS.
display=(env)
[ "${RUNNER_OS:-}" = Linux ] && display=(xvfb-run -a -s "-screen 0 1280x800x24")
step "windows" "${display[@]}" cargo test --locked -p apiclient-window --test system
# A page and the solver's work on it, each ended while the other goes on, in a window with no screen.
step "page alone" bash -c 'node tools/host_build.mjs dev && node testing/page_alone_native.mjs --host out/apiclient-host'
if [ "${RUNNER_OS:-}" = macOS ]; then
  # The processes that read a stranger's bytes, and the cryptography by the instructions of this processor.
  step "font process" cargo test --locked -p apiclient-fonts --no-fail-fast
  # And the one that has the cookies, with the key that the Keychain keeps.
  step "cookie process" bash -c 'cargo test --locked -p apiclient-cookies --no-fail-fast && cargo test --locked -p apiclient-sandbox --lib'
  step "crypto" cargo test --locked -p crypto --no-fail-fast
  step "renderer process" bash -c 'cargo build --locked -p apiclient-host -p apiclient-net-process \
    && cargo test --locked -p apiclient-renderer-process'
fi

report_close
