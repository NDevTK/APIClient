#!/usr/bin/env bash
# Runs one platform's unpacked package (testing/ci/package.sh) on its own runner against the seed $2, from the
# package directory $1, as a person would: headless, then in its window through the package's run script where
# the runner has a display (Linux under Xvfb). Each run is stopped after $3 seconds; it passed when the host wrote
# its solving root's surface naming the seed's host, which the network process fetched and the engine ran: the
# whole result document (@RESULT), which the host prints once at the session's end, or a partial
# (@RESULTDELTA), which is all a window run prints while the person keeps its window open. The result file is $4
# (testing/ci/report.sh).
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
export -f judge
export log seconds host

step "package" bash -c 'cd "$1" && sha256sum -c SHA256SUMS' - "$pkg"
# The step README.md gives a person on a system that restricts unprivileged user namespaces.
if [ "$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = "1" ]; then
  step "apparmor profile" sudo bash "$pkg/apparmor/install.sh" "$pkg/*"
fi
step "sandbox selftest" "$pkg/apiclient-host$exe" --sandbox-selftest --net-process "$pkg/apiclient-net-process$exe"
step "headless run" bash -c 'judge "$1/apiclient-host$2" --engine "$1/qjs.wasm" --store "$3/store" \
  --user-data-dir "$3/headless" --net-process "$1/apiclient-net-process$2" \
  --seed "$4"' - "$pkg" "$exe" "$data" "$seed"
case "${RUNNER_OS:-}" in
  Linux) step "window (run.sh under Xvfb)" bash -c 'APICLIENT_DATA="$2" judge xvfb-run -a -s "-screen 0 1280x800x24" \
           "$1/run.sh" "$3"' - "$pkg" "$data/window" "$seed" ;;
  macOS) step "window (run.sh)" bash -c 'APICLIENT_DATA="$2" judge "$1/run.sh" "$3"' - "$pkg" "$data/window" "$seed" ;;
  Windows) step "window (run.cmd)" bash -c 'APICLIENT_DATA="$(cygpath -w "$2")" judge cmd.exe //c "$(cygpath -w "$1/run.cmd")" "$3"' \
           - "$pkg" "$data/window" "$seed" ;;
esac
report_close
