#!/usr/bin/env bash
# Runs each check that compares what goes over the wire, and what a page and a person see of it, with Chrome's (testing/README.md): $1 is Chrome's
# binary and $2 apiclient-host. Those of the window are testing/window_tests.mjs's, in tests.yml. It says what does not hold, and fails if anything does not.
set -u
chrome="$1" host="$2" red=0
cd "$(dirname "$0")/../.."
# In the order of their letters, one to a line, so that two changes that each add one meet nowhere. After a colon stands the part of a check (`--of`).
names=(
  connections
  cookie_h2
  frame_acts
  frame_pictures
  pickers:changes
  pickers:choices
  pickers:colours
  pickers:dates
  pickers:page
  pickers:slides
  pickers:suggestions
  sounds
  videos
  wire_caches
  wire_clear_site_data
  wire_clusters
  wire_databases
  wire_events
  wire_frame_goes
  wire_frames
  wire_h1
  wire_images
  wire_locks
  wire_mixed
  wire_opaque
  wire_partitioned
  wire_pieces
  wire_ports
  wire_push
  wire_reports
  wire_routes
  wire_scripts
  wire_service_workers
  wire_shared_workers
  wire_strict
  wire_timing
  wire_websocket
  wire_worker_policies
  wire_workers_kept
)
for name in "${names[@]}"; do
  part=()
  [[ $name == *:* ]] && part=(--of "${name#*:}")
  began=$SECONDS
  said="$(timeout 600 node "testing/${name%%:*}_native.mjs" --chrome "$chrome" --host "$host" "${part[@]}" 2>&1)"
  ended=$?
  ((ended == 0)) && { echo "PASS $name ($((SECONDS - began)) s)"; continue; }
  red=$((red + 1))
  if ((ended == 124)); then
    echo "FAIL $name: not at its end after 600 s, stopped; its last lines were"
    grep -v chrome_launch <<<"$said" | tail -8 | cut -c1-1000
  else
    echo "FAIL $name (status $ended)"
    grep -v 'chrome_launch\|^  PASS' <<<"$said" | cut -c1-1000
  fi
done
exit "$((red > 0))"
