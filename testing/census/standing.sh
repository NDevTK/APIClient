#!/bin/bash
# The standing real-site census: at the newest pushed SHA, build the shipped host (census.mjs build), run every
# seed with its Chrome oracle loads (census.mjs run), and when the run ends start again at whatever origin/main
# then names. A run is never stopped for a newer SHA, so every run completes; the SHAs pushed during it are
# skipped, not queued. Each run's output is <out-root>/<sha8>/ (census.md, oracle.md and their .json).
#   testing/census/standing.sh <out-root> [census.mjs run flags...]
# Its PID is written to <out-root>/standing.pid; `kill -TERM <pid>` stops it: the running seed's zone is asked to
# stop (that seed records `census-stopped`), no later seed starts, and the loop exits; a stop that arrives during
# a build waits for the build to end. A build that fails is
# recorded as <out-root>/<sha8>/build.failed with the build's log beside it, and the loop waits for the next SHA.
set -u
out=$1; shift
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
mkdir -p "$out/artifacts"
echo $$ > "$out/standing.pid"
stop=""
child=""
trap 'stop=1; if [ -n "$child" ]; then kill -TERM "$child" 2>/dev/null; fi' TERM INT
# A trapped signal ends `wait` early, so the child is waited on until it has itself ended.
await_child() { wait "$child"; st=$?; while kill -0 "$child" 2>/dev/null; do wait "$child"; st=$?; done; child=""; }
last=""
while [ -z "$stop" ]; do
  git -C "$root" fetch -q origin main
  sha=$(git -C "$root" rev-parse origin/main)
  if [ "$sha" = "$last" ]; then
    sleep 300 & child=$!; await_child
    continue
  fi
  run="$out/${sha:0:8}"
  mkdir -p "$run"
  echo "$(date -Is) $sha build" >> "$out/standing.log"
  node "$here/census.mjs" build "$sha" "$out/artifacts" > "$run/build.log" 2>&1 & child=$!
  await_child
  [ -n "$stop" ] && break
  if [ "$st" -ne 0 ]; then
    echo "build exit $st" > "$run/build.failed"
    echo "$(date -Is) $sha build failed ($st)" >> "$out/standing.log"
    last=$sha
    continue
  fi
  art=$(tail -n 1 "$run/build.log")
  # Two artifact sets are kept: this run's and the previous one, which a reader may still be comparing against.
  for old in $(ls -1dt "$out"/artifacts/census-* 2>/dev/null | tail -n +3); do rm -rf -- "$old"; done
  echo "$(date -Is) $sha run" >> "$out/standing.log"
  node "$here/census.mjs" run "$art" "$run" "$@" > "$run/run.log" 2>&1 & child=$!
  await_child
  echo "$(date -Is) $sha run exit $st" >> "$out/standing.log"
  last=$sha
done
rm -f "$out/standing.pid"
