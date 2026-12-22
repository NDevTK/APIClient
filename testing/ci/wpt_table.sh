#!/usr/bin/env bash
# The shards' area files as one result file. An area of the list with no file, or a file with no summary, is a row that
# says so, and the exit status is then 1. The files' rows go to <out>-files.tsv, where two revisions are compared.
#   wpt_table.sh <out.md> <areas> <area files' directory>
set -u
out="$1" areas="$2" dir="$3" bad=0
{
  echo "# web-platform-tests"
  echo "revision: $(git rev-parse HEAD)"
  echo "corpus: $(sed -n 's/^const WPT_REV = "\(.*\)";/\1/p' engine/wpt.mjs)"
  echo "run: ${GITHUB_SERVER_URL:-}/${GITHUB_REPOSITORY:-}/actions/runs/${GITHUB_RUN_ID:-} attempt ${GITHUB_RUN_ATTEMPT:-}"
  echo; echo "| area | runs | pass | fail | notrun | aborted | errored | s |"; echo "|---|---|---|---|---|---|---|---|"
} > "$out"
while read -r a; do
  [ -n "$a" ] || continue
  f="$dir/$(tr '/' '-' <<< "$a").txt"
  s="$(sed -n 's/^seconds: //p' "$f" 2>/dev/null)"
  if [ ! -f "$f" ]; then echo "| $a | NO ROW | | | | | | |"; bad=1
  elif grep -q '^NO SUMMARY' "$f"; then echo "| $a | NO SUMMARY | | | | | | $s |"; bad=1
  else sed -nE "s/^  (\S+) +runs +([0-9]+) +pass +([0-9]+) +fail +([0-9]+) +notrun +([0-9]+) +aborted +([0-9]+) +errored +([0-9]+).*/| \1 | \2 | \3 | \4 | \5 | \6 | \7 | $s |/p" "$f"
  fi >> "$out"
done < "$areas"
{
  echo; echo "What aborted the most runs:"; echo '```'
  sed -n '/^aborts:/,/^failures:/p' "$dir"/*.txt | grep -E '^ +[0-9]+ ' \
    | awk '{n=$1; $1=""; c[$0]+=n} END{for(k in c) printf "%6d%s\n", c[k], k}' | sort -rn | head -60
  echo '```'
} >> "$out"
cat "$dir"/*.tsv 2>/dev/null | LC_ALL=C sort > "${out%.md}-files.tsv"
cat "$out"
exit $bad
