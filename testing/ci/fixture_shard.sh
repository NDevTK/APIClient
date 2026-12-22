#!/usr/bin/env bash
# One shard of the native fixture run: every <shards>th document of the list $5 from the <shard>th, four at a time, by
# the binary $1; then the shard's share of the list $6 through engine/replaygate.mjs. Rows go to $4.
#   fixture_shard.sh <binary> <shard> <shards> <rows.tsv> <documents> <replayed documents>
# ROOT is the tree under test, this script's own where it is unset. A row is mode, document, verdict, seconds and the
# first line that says why. An entry `name@n` runs at that work quantum.
set -u
bin="$(realpath "$1")" shard="$2" shards="$3" rows="$4" docs="$(realpath "$5")" replay="$(realpath "$6")"
cd "${ROOT:-$(dirname "$0")/../..}" || exit 2
logs="$(mktemp -d)"
mkdir -p "$(dirname "$rows")"; : > "$rows"; rows="$(realpath "$rows")"
export bin rows logs
share() { awk -v s="$shard" -v n="$shards" 'NF && (NR - 1) % n == s' "$1"; }

# RLIMIT_CORE 1 and not 0: a core_pattern naming a program ignores 0 (core(5)).
one() {
  local d="${1%@*}" q="" t0 rc why
  [ "$d" = "$1" ] || q="--slice-work ${1#*@}"
  t0=$(date +%s)
  # shellcheck disable=SC2086
  (cd engine/host && prlimit --core=1:1 timeout 420 "$bin" --doc "$d" $q) > "$logs/$1.log" 2>&1 < /dev/null
  rc=$?
  why="$(grep -a -m1 -E '^@(WHY|E) ' "$logs/$1.log" || grep -a '^@H ' "$logs/$1.log" | tail -1)"
  case $rc in 0) v=PASS why="" ;; 124) v=TIMEOUT ;; 1) v=FAIL ;; *) v="ABORT($rc)" ;; esac
  printf 'plain\t%s\t%s\t%s\t%s\n' "$1" "$v" "$(($(date +%s) - t0))" "$(tr '\t|' '  ' <<< "$why" | cut -c1-600)" >> "$rows"
  rm -f "$logs/$1.log"
}
again() {
  local t0 line
  t0=$(date +%s)
  line="$(prlimit --core=1:1 node engine/replaygate.mjs --bin "$bin" --out "$logs/r-$1" --timeout 120 "$1" 2>&1 \
          | grep -a "^\[replaygate\] $1: " | tail -1 | sed "s/^\[replaygate\] $1: //")"
  printf 'replay\t%s\t%s\t%s\t%s\n' "$1" "$(sed 's/[ ,].*//' <<< "${line:-NOTHING}")" "$(($(date +%s) - t0))" \
         "$(tr '\t|' '  ' <<< "$line" | cut -c1-600)" >> "$rows"
  rm -rf "$logs/r-$1"
}
export -f one again
share "$docs" | xargs -P 4 -I{} bash -c 'one "$1"' - {}
share "$replay" | xargs -P 3 -I{} bash -c 'again "$1"' - {}
want=$(($(share "$docs" | wc -l) + $(share "$replay" | wc -l))) got=$(wc -l < "$rows")
echo "shard $shard of $shards: $got of $want rows"
[ "$got" -eq "$want" ]
