#!/usr/bin/env bash
# Runs one platform's unpacked package (testing/ci/package.sh) on its own runner against the seed $2, from the
# package directory $1, as a person would: headless, then in its window by the program and an address alone where
# the runner has a display (Linux under Xvfb), and with nothing at all. Each run is stopped after $3 seconds; it passed when the host shows
# the seed's page, which the network process fetched (@SEED), and gave it to a renderer (@SOLVING), whose process is still
# there. Last, a second start on the profile of a running one, and two sessions on one profile with a person's acts in a
# window with no screen (testing/window_native.mjs). The result file is $4 (testing/ci/report.sh), with a file `opens` beside it
# where the package started and showed the seed.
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
  grep -E '^\[host\] @(SEED|SOLVING|SOLVED|SOLVERGONE|PAGEGONE|GAP|FOUND) ' "$log" | cut -c 1-300
  grep '^\[host\] @SOLVING ' "$log" | grep -F '"solved":true' | grep -q -F "$host" && ! grep -qE '^\[host\] @(SOLVER|PAGE)GONE ' "$log"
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

# The step README.md gives a person on a system that restricts unprivileged user namespaces.
if [ "$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = "1" ]; then
  step "apparmor profile" sudo bash "$pkg/apparmor/install.sh" "$pkg/*"
fi
step "sandbox selftest" "$pkg/apiclient-host$exe" --sandbox-selftest
step "headless run" bash -c 'judge "$1/apiclient-host$2" --user-data-dir "$3/headless" --seed "$4"' - "$pkg" "$exe" "$data" "$seed"
case "${RUNNER_OS:-}" in
  Linux) step "window (under Xvfb)" bash -c 'APICLIENT_DATA="$2" judge xvfb-run -a -s "-screen 0 1280x800x24" \
           "$1/apiclient-host" "$3"' - "$pkg" "$data/window" "$seed" ;;
  macOS) step "window" bash -c 'APICLIENT_DATA="$2" judge "$1/apiclient-host" "$3"' - "$pkg" "$data/window" "$seed" ;;
  Windows) step "window" bash -c 'APICLIENT_DATA="$(cygpath -w "$2")" judge "$1/apiclient-host.exe" "$3"' \
           - "$pkg" "$data/window" "$seed" ;;
esac
# With nothing at all, as a double click starts it: a window on a profile of the person's.
display=()
[ "${RUNNER_OS:-}" = "Linux" ] && display=(xvfb-run -a -s "-screen 0 1280x800x24")
step "a start with no arguments" ${display[@]+"${display[@]}"} node testing/ci/window_on_screen.mjs "$pkg/apiclient-host$exe" "$(dirname "$out")/screen.png"
if [ -n "$exe" ]; then
  step "its name and icon" powershell -NoProfile -Command "Add-Type -AssemblyName System.Drawing; \$of = (Get-Item '$(cygpath -w "$pkg/apiclient-host.exe")'); \
    \$of.VersionInfo | Format-List FileDescription, ProductName, ProductVersion; \$icon = [System.Drawing.Icon]::ExtractAssociatedIcon(\$of.FullName).ToBitmap(); \
    \$blue = \$icon.GetPixel(16, 6); \$blue.ToString(); if (\$of.VersionInfo.FileDescription -ne 'APIClient' -or \$blue.B -lt 200) { exit 1 }"
fi
# What a person needs of a download: it starts, its sandbox holds and it shows a page. The steps behind this are tests of the browser.
[ "$red" -ne 0 ] || touch "$(dirname "$out")/opens"
# The entry of the desktop's menu: written, of the programs where they were unpacked, and gone again.
in_menu() {
  export XDG_DATA_HOME="$2"
  local entry="$2/applications/apiclient.desktop" icon="$2/icons/hicolor/scalable/apps/apiclient.svg"
  "$1/menu/install.sh" && cat "$entry" && grep -qxF "Exec=\"$1/apiclient-host\" -- %u" "$entry" && [ -x "$1/apiclient-host" ] && cmp "$1/menu/apiclient.svg" "$icon" || return 1
  "$1/menu/install.sh" remove && [ ! -e "$entry" ] && [ ! -e "$icon" ]
}
[ "${RUNNER_OS:-}" != "Linux" ] || step "the desktop's menu" bash -c "$(declare -f in_menu); in_menu \"\$@\"" - "$pkg" "$data/menu"
window=("$pkg/apiclient-host$exe" --user-data-dir "$data/two" --window)
# The function goes in the command's text: xvfb-run's shell passes no exported function on.
# The bash of macOS, 3.2, takes an empty list for one that is not set.
step "a second start on one profile" ${display[@]+"${display[@]}"} bash -c "$(declare -f two_starts); two_starts \"\$@\"" - "${window[@]}"
step "what a person does in the window" node testing/window_native.mjs --host "$pkg/apiclient-host$exe"
step "the size that a page finds as it loads" node testing/window_size_native.mjs --host "$pkg/apiclient-host$exe" --starts 5
step "each act of a person in the window" node testing/window_acts_native.mjs --host "$pkg/apiclient-host$exe"
step "the system's clipboard" ${display[@]+"${display[@]}"} node testing/window_clipboard_native.mjs --host "$pkg/apiclient-host$exe"
step "a request of the solver panel that a person sends" node testing/window_sends_native.mjs --host "$pkg/apiclient-host$exe"
step "a signed request that the page makes again for a person" node testing/window_composes_native.mjs --host "$pkg/apiclient-host$exe"
step "the address bar, the history and the last session" node testing/window_omnibox_native.mjs --host "$pkg/apiclient-host$exe"
step "several pages in one window" node testing/window_tabs_native.mjs --host "$pkg/apiclient-host$exe"
step "more pages that are solved than the machine has cores" node testing/window_solvers_native.mjs --host "$pkg/apiclient-host$exe"
step "what two tabs of a site keep" node testing/window_caches_native.mjs --host "$pkg/apiclient-host$exe"
step "a page that does not answer the person" node testing/window_silent_native.mjs --host "$pkg/apiclient-host$exe"
step "whose page it is that the address bar says" node testing/window_address_native.mjs --host "$pkg/apiclient-host$exe"
step "a window for each popup of a page" node testing/window_popups_native.mjs --host "$pkg/apiclient-host$exe"
step "an element that has the whole screen" node testing/window_full_screen_native.mjs --host "$pkg/apiclient-host$exe"
step "a window that the system draws no frame for" node testing/window_frame_native.mjs --host "$pkg/apiclient-host$exe"
step "the marker that a person gives an origin" node testing/window_marker_native.mjs --host "$pkg/apiclient-host$exe"
step "a site that no other one reaches" node testing/window_isolated_native.mjs --host "$pkg/apiclient-host$exe"
step "the windows that a person opens" node testing/window_browsers_native.mjs --host "$pkg/apiclient-host$exe"
report_close
