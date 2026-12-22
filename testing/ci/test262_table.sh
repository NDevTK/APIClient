#!/bin/bash
# The corpus shards' logs as one result file: the summed count, which testing/ci/results_site.mjs reads, only where every
# shard printed its own; then each shard's summary and failing lines.
#   test262_table.sh <out.md> <shards> <logs dir>    (a shard's log is <k>.log)
set -euo pipefail
out="$1" n="$2" logs="$3" bad=0 ran=0 missing=
for ((k = 0; k < n; k++)); do
  line="$(grep -aoE '^  [0-9]+/[0-9]+ errors' "$logs/$k.log" 2>/dev/null | head -1 || true)"
  if [ -z "$line" ]; then missing="$missing $k"; continue; fi
  c="${line% errors}"; bad=$((bad + ${c%/*})); ran=$((ran + ${c#*/}))
done
{
  echo "# test262"
  echo "revision: $(git rev-parse HEAD)"
  echo "corpus: $(git ls-tree HEAD engine/qjs/test262 | awk '{ print $3 }')"
  echo "run: $GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID attempt $GITHUB_RUN_ATTEMPT"
  echo
  if [ -z "$missing" ]; then echo "  $bad/$ran errors"
  else echo "no total: part(s)$missing of $n printed no summary; the others had $bad errors in $ran executions"; fi
  for ((k = 0; k < n; k++)); do
    echo; echo "## part $k of $n"; echo '```'
    sed -n '/^=* test262 (feature) =*$/,$p' "$logs/$k.log" 2>/dev/null | cut -c1-400 | head -150 || true; echo '```'
  done
} > "$out"
[ -z "$missing" ] && [ "$bad" = 0 ]
