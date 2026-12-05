#!/usr/bin/env bash
# The native host's portability matrix on one runner: each step's command, exit status and output tail, written
# to the result file named by $1. Steps are independent, so a red step does not hide the ones after it; the
# job's own status is the count of red steps. The network process is excluded because its build.rs links the
# libcurl-impersonate tree engine/curl_impersonate.mjs builds on Linux only.
set -u
out="$1"
cd "$(dirname "$0")/../../host" || exit 2
# The source revision every member's build script names its artifacts by (host/build_revision.rs).
APICLIENT_REVISION="$(node ../engine/native_host.mjs --revision)" || exit 2
export APICLIENT_REVISION
mkdir -p "$(dirname "$out")"
: > "$out"
red=0

step() {
  local name="$1"; shift
  local log start end rc
  log="$(mktemp)"
  start=$(date +%s)
  "$@" > "$log" 2>&1
  rc=$?
  end=$(date +%s)
  [ "$rc" -eq 0 ] || red=$((red + 1))
  {
    echo "## $name"
    echo "command: $*"
    echo "exit: $rc"
    echo "seconds: $((end - start))"
    echo '```'
    tail -n 80 "$log"
    echo '```'
    # Every test binary the step ran and its result line, wherever they sit in the log, so a green step
    # still says which targets ran and how many tests each held. A custom-harness target (harness = false)
    # writes its own verdict, "<target>: every row holds", in place of libtest's result line.
    if grep -q -E '^ +Running |^test result:|: every row holds$' "$log"; then
      echo "ran:"
      echo '```'
      grep -E '^ +Running |^test result:|: every row holds$' "$log"
      echo '```'
    fi
    # A red step's own reasons, wherever they sit in its log: each panic, record, failure list and error
    # with the lines around it, so a failing target's cause survives a long run's tail.
    if [ "$rc" -ne 0 ]; then
      echo "reasons:"
      echo '```'
      grep -n -E -B3 -A25 'panicked at|^@E |FAILED|^failures:|^error(\[|:)' "$log" | head -n 600
      echo '```'
    fi
    echo
  } >> "$out"
  rm -f "$log"
}

{
  echo "# host matrix"
  echo "runner: ${RUNNER_OS:-unknown} ${RUNNER_ARCH:-unknown} (${ImageOS:-unknown} ${ImageVersion:-})"
  echo "revision: $(git rev-parse HEAD)"
  echo "run: ${GITHUB_SERVER_URL:-}/${GITHUB_REPOSITORY:-}/actions/runs/${GITHUB_RUN_ID:-} attempt ${GITHUB_RUN_ATTEMPT:-}"
  echo
} >> "$out"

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

echo "red steps: $red" >> "$out"
exit "$red"
