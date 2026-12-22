#!/usr/bin/env bash
# Says whether a corpus runs: `run=true`, or `run=false` where ci-results holds a table of it from the last 12 hours or
# one of a revision whose files under the named paths are those of <sha>.
#   once_a_day.sh <table> <path>... <sha>
set -eu
table="$1"; shift
sha="${*: -1}"; set -- "${@:1:$#-1}"
last=$(git log -1 --format=%ct origin/ci-results -- "ci/*/$table")
if [ -n "$last" ] && [ $(($(date +%s) - last)) -lt $((12 * 3600)) ]; then echo "$table was written $(date -u -d "@$last")" >&2; echo run=false; exit; fi
while read -r tested; do
  if git diff --quiet "$tested" "$sha" -- "$@" 2>/dev/null; then echo "$table of $tested covers $sha" >&2; echo run=false; exit; fi
done < <(git ls-tree -r --name-only origin/ci-results ci | sed -n "s,^ci/\([0-9a-f]*\)/${table//./\\.}\$,\1,p")
echo run=true
