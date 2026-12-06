#!/usr/bin/env bash
# The native host's portability matrix on one runner: each step's command, exit status and output tail, written
# to the result file named by $1 (testing/ci/report.sh); the job's own status is the count of red steps. The
# network process's build.rs links the libcurl-impersonate tree engine/curl_impersonate.mjs builds, so the tree
# is built first, with the tools .github/actions/curl-toolchain installs; where it did not build, every other
# member is still linted and tested, and its step is the red that says why.
set -u
out="$1"
cd "$(dirname "$0")/../../host" || exit 2
# The source revision every member's build script names its artifacts by (host/build_revision.rs).
APICLIENT_REVISION="$(node ../engine/native_host.mjs --revision)" || exit 2
export APICLIENT_REVISION
. "../testing/ci/report.sh"
report_open "$out" "host matrix"

PROFILE=(--locked --profile host-dev)
step "toolchain" rustc -vV
step "curl-impersonate" node ../engine/curl_impersonate.mjs
if curl_env="$(node ../engine/native_host.mjs --curl-env)"; then
  eval "$curl_env"
  EXCLUDE=(--workspace)
else
  EXCLUDE=(--workspace --exclude apiclient-net-process)
fi
step "fmt" cargo fmt --check
step "clippy" cargo clippy "${PROFILE[@]}" "${EXCLUDE[@]}" --all-targets -- -D warnings
# The sandbox probe and its controls, which only the probe feature builds (host/sandbox/Cargo.toml).
step "clippy (probe)" cargo clippy "${PROFILE[@]}" -p apiclient-sandbox --features probe --all-targets -- -D warnings
# A Linux runner that restricts unprivileged user namespaces gets the AppArmor profile a person's install
# would carry (host/sandbox/apparmor), for this build tree's binaries and the drivers the wire step installs
# (engine/native_host.mjs's native-drivers), before anything starts a sandbox.
if [ "$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = "1" ]; then
  step "apparmor profile" sudo bash sandbox/apparmor/install.sh \
    "$PWD/target/host-dev/** $(cd .. && pwd)/engine/host/out/native-drivers/*"
fi
step "test" cargo test "${PROFILE[@]}" "${EXCLUDE[@]}" --no-fail-fast
step "sandbox probe" cargo run "${PROFILE[@]}" -p apiclient-sandbox --features probe --example sandbox_probe
# The network process's wire against the followed Chrome on this OS (testing/wire_native.mjs), where the stack
# built: Chrome for Testing navigates, the same requests are replayed through the sandboxed network process, and
# the two captures are compared. The capture's certificate takes OpenSSL 1.1.1 or later (Homebrew's on macOS).
if [ "${EXCLUDE[*]}" = "--workspace" ]; then
  [ "${RUNNER_OS:-}" = macOS ] && PATH="$(brew --prefix openssl@3)/bin:$PATH"
  step "wire" bash -c 'chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
    && node ../testing/wire_native.mjs --chrome "$chrome" --build-stack 1' - "${RUNNER_TEMP:-$(mktemp -d)}/cft"
fi

report_close
