#!/usr/bin/env bash
# The shards' rows as one result file: the counts by mode and verdict, then every row that is not a pass.
#   fixture_table.sh <out.md> <documents> <replayed documents> <rows.tsv>...
# Exits 1 where a document of the lists has no row, so a lost shard is not read as a pass.
set -u
out="$1" docs="$2" replay="$3"; shift 3
all="$(mktemp)"; cat "$@" > "$all"
missing="$(comm -23 <( (awk 'NF{print "plain\t" $1}' "$docs"; awk 'NF{print "replay\t" $1}' "$replay") | sort) \
                    <(cut -f1,2 "$all" | sort))"
{
  echo "# native fixture documents"
  echo "revision: $(git rev-parse HEAD)"
  echo "run: ${GITHUB_SERVER_URL:-}/${GITHUB_REPOSITORY:-}/actions/runs/${GITHUB_RUN_ID:-} attempt ${GITHUB_RUN_ATTEMPT:-}"
  echo
  cut -f1,3 "$all" | sort | uniq -c | awk '{print "- " $2 " " $3 ": " $1}'
  [ -z "$missing" ] || { echo "- NO ROW: $(wc -l <<< "$missing")"; }
  echo; echo "| mode | document | verdict | s | why |"; echo "|---|---|---|---|---|"
  awk -F'\t' '$3 != "PASS"{printf "| %s | %s | %s | %s | %s |\n", $1, $2, $3, $4, $5}' "$all" | sort
  [ -z "$missing" ] || awk -F'\t' '{printf "| %s | %s | NO ROW | | |\n", $1, $2}' <<< "$missing"
  echo; echo "passes, with seconds:"
  awk -F'\t' '$3 == "PASS"{printf "%s:%s(%s) ", $1, $2, $4}' "$all"; echo
} > "$out"
sed -n '1,/^passes/p' "$out"
[ -z "$missing" ]
