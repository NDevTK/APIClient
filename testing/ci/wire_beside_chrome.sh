#!/usr/bin/env bash
# Runs each check that compares what goes over the wire, and what a page and a person see of it, with Chrome's (testing/README.md): $1 is Chrome's
# binary and $2 apiclient-host. It says what does not hold, and fails if anything does not.
set -u
chrome="$1" host="$2" red=0
cd "$(dirname "$0")/../.."
# In the order of their letters, one to a line, so that two changes that each add one meet nowhere.
names=(
  connections
  cookie_h2
  frame_acts
  frame_pictures
  pickers
  window_composing
  window_history
  window_keys
  window_lines
  window_openers
  window_typing
  window_zoom
  wire_caches
  wire_clusters
  wire_events
  wire_frame_goes
  wire_frames
  wire_h1
  wire_mixed
  wire_partitioned
  wire_pieces
  wire_ports
  wire_scripts
  wire_service_workers
  wire_shared_workers
  wire_timing
  wire_websocket
  wire_worker_policies
  wire_workers_kept
)
for name in "${names[@]}"; do
  said="$(timeout 600 node "testing/${name}_native.mjs" --chrome "$chrome" --host "$host" 2>&1)" && { echo "PASS $name"; continue; }
  red=$((red + 1))
  echo "FAIL $name"
  grep -v 'chrome_launch\|^  PASS' <<<"$said" | cut -c1-1000
done
exit "$((red > 0))"
