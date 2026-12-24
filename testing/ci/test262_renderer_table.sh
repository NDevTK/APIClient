#!/usr/bin/env bash
# A run of renderer/js/examples/test262.rs as a result file: its summary, the line testing/ci/results_site.mjs reads, what
# did not pass by its reason and by its directory.
#   test262_renderer_table.sh <directory with runs.txt and summary.txt>
set -euo pipefail
runs="$1/runs.txt" summary="$1/summary.txt"
echo "# test262 on the renderer's JavaScript engine"
echo "revision: $(git rev-parse HEAD)"
echo "corpus: $(git ls-tree HEAD engine/qjs/test262 | awk '{ print $3 }')"
echo "run: $GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID attempt $GITHUB_RUN_ATTEMPT"
echo
if [ -s "$runs" ]; then
  # A line is the path, the mode, and what came of the run.
  awk '$3 == "left" { next } { ran++ } $3 != "ok" { bad++ } END { printf "  %d/%d errors\n", bad, ran }' "$runs"
else
  echo "no total: the run wrote no results"
fi
echo; echo '```'; tail -n 40 "$summary"; echo '```'
[ -s "$runs" ] || exit 0
echo; echo "## Not passing, by directory"; echo; echo "| directory | not passing | runs |"; echo "|---|---|---|"
awk '$3 == "left" { next } { n = split($1, p, "/"); d = p[1] (n > 2 ? "/" p[2] : ""); ran[d]++; if ($3 != "ok") bad[d]++ }
     END { for (d in bad) printf "| %s | %d | %d |\n", d, bad[d], ran[d] }' "$runs" | sort -t'|' -k3 -rn | head -60
echo; echo "## The commonest reasons"; echo; echo '```'
awk '$3 != "ok" && $3 != "left" { $1 = $2 = ""; print substr($0, 3, 160) }' "$runs" | sort | uniq -c | sort -rn | head -60
echo '```'
