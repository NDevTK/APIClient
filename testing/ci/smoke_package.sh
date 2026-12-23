#!/usr/bin/env bash
# Runs one platform's unpacked package (testing/ci/package.sh) on its own runner against the seed $2, from the
# package directory $1, as a person would: headless, then in its window through the package's run script where
# the runner has a display (Linux under Xvfb). Each run is stopped after $3 seconds; it passed when the host wrote
# its solving root's surface naming the seed's host, which the network process fetched and the engine ran: the
# whole result document (@RESULT), which the host prints once at the session's end, or a partial
# (@RESULTDELTA), which is all a window run prints while the person keeps its window open. Last, a second start on the
# profile of a running one, and two sessions on one profile with a person's acts in a window with no screen
# (testing/two_sessions_native.mjs). The result file is $4 (testing/ci/report.sh).
set -u
pkg="$(cd "$1" && pwd)" seed="$2" seconds="$3" out="$4"
cd "$(dirname "$0")/../.." || exit 2
. testing/ci/report.sh
report_open "$out" "$(basename "$pkg") on $seed"
exe=""
[ "${RUNNER_OS:-}" = "Windows" ] && exe=".exe"
host="$(echo "$seed" | sed -E 's|^[a-z]+://([^/:]+).*|\1|')"
data="$(mktemp -d)"
log="$data/run.log"

# The run's log, stopped after $seconds, then judged: its tail is the step's output.
judge() {
  timeout -s INT -k 30 "$seconds" "$@" > "$log" 2>&1
  echo "stopped with status $? after at most $seconds s"
  grep -E '^@E |panicked|DFAIL' "$log" | head -n 20
  grep -c '^@RESULT ' "$log" | sed 's/^/@RESULT lines: /'
  grep -c '^@RESULTDELTA ' "$log" | sed 's/^/@RESULTDELTA lines: /'
  grep -E '^@RESULT(DELTA)? ' "$log" | grep -q -F "$host"
}
# Two starts on one profile (host/src/process_singleton.rs), the host's arguments but its seed given: the second hands
# its address to the first and ends with status 0, and the first loads it.
two_starts() {
  local second="${seed%/}/?second" first i status
  "$@" --seed "$seed" > "$data/first.log" 2>&1 &
  first=$!
  for ((i = 0; i < seconds; i++)); do grep -q '^\[host\] @SEED ' "$data/first.log" && break; sleep 1; done
  timeout -k 30 60 "$@" --seed "$second" > "$data/second.log" 2>&1
  status=$?
  echo "the second start ended with status $status and said:"
  head -n 5 "$data/second.log"
  for ((i = 0; i < 60; i++)); do grep '^\[host\] @SEED ' "$data/first.log" | grep -q -F "$second" && break; sleep 1; done
  echo "the first start's loads:"
  grep '^\[host\] @SEED ' "$data/first.log" | cut -c 1-200
  kill "$first"
  [ "$status" = 0 ] && grep -q '^Opening in existing browser session' "$data/second.log" && [ "$i" -lt 60 ]
}
export -f judge
export data log seconds host seed

step "package" bash -c 'cd "$1" && sha256sum -c SHA256SUMS' - "$pkg"
# The step README.md gives a person on a system that restricts unprivileged user namespaces.
if [ "$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = "1" ]; then
  step "apparmor profile" sudo bash "$pkg/apparmor/install.sh" "$pkg/*"
fi
step "sandbox selftest" "$pkg/apiclient-host$exe" --sandbox-selftest --net-process "$pkg/apiclient-net-process$exe"
step "headless run" bash -c 'judge "$1/apiclient-host$2" --engine "$1/qjs.cwasm" \
  --user-data-dir "$3/headless" --net-process "$1/apiclient-net-process$2" \
  --seed "$4"' - "$pkg" "$exe" "$data" "$seed"
case "${RUNNER_OS:-}" in
  Linux) step "window (run.sh under Xvfb)" bash -c 'APICLIENT_DATA="$2" judge xvfb-run -a -s "-screen 0 1280x800x24" \
           "$1/run.sh" "$3"' - "$pkg" "$data/window" "$seed" ;;
  macOS) step "window (run.sh)" bash -c 'APICLIENT_DATA="$2" judge "$1/run.sh" "$3"' - "$pkg" "$data/window" "$seed" ;;
  Windows) step "window (run.cmd)" bash -c 'APICLIENT_DATA="$(cygpath -w "$2")" judge cmd.exe //c "$(cygpath -w "$1/run.cmd")" "$3"' \
           - "$pkg" "$data/window" "$seed" ;;
esac
window=("$pkg/apiclient-host$exe" --engine "$pkg/qjs.cwasm" --user-data-dir "$data/two" \
  --net-process "$pkg/apiclient-net-process$exe" --window)
display=()
[ "${RUNNER_OS:-}" = "Linux" ] && display=(xvfb-run -a -s "-screen 0 1280x800x24")
# The function goes in the command's text: xvfb-run's shell passes no exported function on.
step "a second start on one profile" "${display[@]}" bash -c "$(declare -f two_starts); two_starts \"\$@\"" - "${window[@]}"
step "the window follows the page" node testing/page_navigation_native.mjs --host "$pkg/apiclient-host$exe" \
  --engine "$pkg/qjs.cwasm"
step "the window closes on a server that never answers" node testing/quit_requests_native.mjs --host "$pkg/apiclient-host$exe" \
  --engine "$pkg/qjs.cwasm"
step "two sessions on one profile" node testing/two_sessions_native.mjs --host "$pkg/apiclient-host$exe" \
  --engine "$pkg/qjs.cwasm"
report_close
