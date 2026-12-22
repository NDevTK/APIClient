#!/usr/bin/env bash
# One shard of the web-platform-tests run: every <shards>th area of the list $4 from the <shard>th, three at a time,
# through engine/wpt.mjs. Each area's own summary line goes to $3/<area with dashes>.txt with the aborts it names, and one
# row per test file (path, pass, fail, notrun, harness status) to $3/<area with dashes>.tsv.
#   wpt_shard.sh <shard> <shards> <out dir> <areas>
set -u
shard="$1" shards="$2" areas="$(realpath "$4")"
mkdir -p "$3"; out="$(realpath "$3")"
cd "${ROOT:-$(dirname "$0")/../..}" || exit 2
export out
one() {
  local log t0 f
  log="$(mktemp)" f="$out/$(tr '/' '-' <<< "$1").txt" t0=$(date +%s)
  timeout 10000 node engine/wpt.mjs "$1" > "$log" 2>&1; rc=$?
  {
    echo "area: $1"; echo "exit: $rc"; echo "seconds: $(($(date +%s) - t0))"
    awk '/^  ---- summary/{f=1; next} /^  ----/{f=0} f' "$log" | grep -E '^  \S+ +runs +[0-9]+' || echo "NO SUMMARY: $(tail -n 3 "$log" | tr '\n' ' ' | cut -c1-500)"
    echo "aborts:"
    grep -aoE '\[engine/[^]]+\] .{0,160}|\[host/[^]]+\] .{0,160}' "$log" | sort | uniq -c | sort -rn | head -25
    echo "failures:"
    grep -aE '^  +(FAIL|NOTRUN|TIMEOUT)\b' "$log" | cut -c1-240 | head -200
  } > "$f"
  sed -nE 's/^ *RAN +(.*[^ ]) +subtests +[0-9]+ +\[pass ([0-9]+) +fail ([0-9]+) +notrun ([0-9]+)\] +harness ([^ ]+)( +— THE FILE ABORTED)?.*/\1\t\2\t\3\t\4\t\5\6/p; s/^ *ABORT +([^ ]+) +\[([A-Z-]+)\].*/\1\t\t\t\tABORT \2/p' \
    "$log" | sed 's/ *— THE FILE ABORTED/ aborted/' | LC_ALL=C sort > "${f%.txt}.tsv"
  rm -f "$log"
}
export -f one
awk -v s="$shard" -v n="$shards" 'NF && (NR - 1) % n == s' "$areas" | xargs -P 3 -I{} bash -c 'one "$1"' - {}
