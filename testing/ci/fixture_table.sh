#!/usr/bin/env bash
# The shards' rows as one result file: the counts by mode and verdict, then every row that is not a pass.
#   fixture_table.sh <out.md> <documents> <replayed documents> <rows.tsv>...
# Exits 1 where a document of the lists has no row, so a lost shard is not read as a pass, and where a document does not
# pass here that passes in main's newest whole table or is not in it, so a green run is one that broke nothing. A document
# that is red on main is listed and turns nothing red.
set -u
out="$1" docs="$2" replay="$3"; shift 3
all="$(mktemp)"; cat "$@" > "$all"
missing="$(comm -23 <( (awk 'NF{print "plain\t" $1}' "$docs"; awk 'NF{print "replay\t" $1}' "$replay") | sort) \
                    <(cut -f1,2 "$all" | sort))"
# main's newest commit whose table on the ci-results branch is a whole suite's, as "<sha>" on the first line and the
# "mode:document" of its rows that are no pass on the second; nothing where none is found.
base_table() (
  set -e
  [ -n "${GITHUB_TOKEN:-}" ] && [ -n "${GITHUB_REPOSITORY:-}" ]
  cd "$(mktemp -d)"
  git init -q
  git fetch -q --depth 1 "https://x-access-token:$GITHUB_TOKEN@github.com/$GITHUB_REPOSITORY.git" ci-results
  curl -sf -H "Authorization: Bearer $GITHUB_TOKEN" \
    "https://api.github.com/repos/$GITHUB_REPOSITORY/commits?sha=main&per_page=100" |
    sed -n 's/^    "sha": "\([0-9a-f]\{40\}\)",$/\1/p' > shas
  while read -r sha; do
    git show "FETCH_HEAD:ci/$sha/fixtures.md" > t 2>/dev/null || continue
    [ "$(sed -n 's/^- plain PASS: //p' t)" -gt 500 ] 2>/dev/null || continue
    echo "$sha"
    awk -F' *[|] *' '$2 == "plain" || $2 == "replay"{print $2 ":" $3}' t | sort | tr '\n' ' '; echo
    exit 0
  done < shas
  exit 1
)
base="$(base_table 2>/dev/null)" || base=""
broken=""
[ -z "$base" ] || broken="$(awk -F'\t' '$3 != "PASS"{print $1 ":" $2, $3}' "$all" | sort |
  join -v1 - <(sed -n 2p <<< "$base" | tr ' ' '\n' | sed '/^$/d' | sort))"
{
  echo "# native fixture documents"
  echo "revision: $(git rev-parse HEAD)"
  echo "run: ${GITHUB_SERVER_URL:-}/${GITHUB_REPOSITORY:-}/actions/runs/${GITHUB_RUN_ID:-} attempt ${GITHUB_RUN_ATTEMPT:-}"
  echo
  cut -f1,3 "$all" | sort | uniq -c | awk '{print "- " $2 " " $3 ": " $1}'
  [ -z "$missing" ] || { echo "- NO ROW: $(wc -l <<< "$missing")"; }
  if [ -z "$base" ]; then echo; echo "NOT COMPARED with main: no whole table of a main commit was found."
  elif [ -n "$broken" ]; then
    echo; echo "BROKEN HERE: passes, or is not there, at main $(head -1 <<< "$base"):"; sed 's/^/* /' <<< "$broken"
  else echo; echo "Nothing broken against main $(head -1 <<< "$base")."; fi
  echo; echo "| mode | document | verdict | s | why |"; echo "|---|---|---|---|---|"
  awk -F'\t' '$3 != "PASS"{printf "| %s | %s | %s | %s | %s |\n", $1, $2, $3, $4, $5}' "$all" | sort
  [ -z "$missing" ] || awk -F'\t' '{printf "| %s | %s | NO ROW | | |\n", $1, $2}' <<< "$missing"
  echo; echo "passes, with seconds:"
  awk -F'\t' '$3 == "PASS"{printf "%s:%s(%s) ", $1, $2, $4}' "$all"; echo
} > "$out"
sed -n '1,/^passes/p' "$out"
[ -z "$missing" ] && [ -z "$broken" ]
