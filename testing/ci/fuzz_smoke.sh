#!/usr/bin/env bash
# The bounded CI smoke of the host's fuzz targets (host/net_stack/fuzz, host/renderer/fuzz): each target built with cargo-fuzz
# (libFuzzer coverage, debug assertions on, no sanitizer, so the pinned stable toolchain builds it) and run for
# $2 seconds from its checked-in corpus, new inputs going to a scratch directory so the corpus stays as checked
# in, with the target's libFuzzer dictionary where dict/<target>.dict carries Chromium's. A crash leaves its input in fuzz/artifacts/<target>, quoted in the step's output. The result file is $1.
# The host's build scripts name their artifacts by the source revision (host/build_revision.rs), so it is set here.
set -u
out="$1" seconds="$2"
cd "$(dirname "$0")/../../host" || exit 2
APICLIENT_REVISION="$(node ../engine/native_host.mjs --revision)" || exit 2
export APICLIENT_REVISION
. ../testing/ci/report.sh
report_open "$out" "host fuzz smoke"
step "cargo-fuzz" cargo install cargo-fuzz --version 0.13.2 --locked
for fuzz in net_stack/fuzz renderer/fuzz; do
  step "build $fuzz" env -C "$fuzz" cargo fuzz build -s none
done

# The run of one target, <crate>/fuzz/fuzz_targets/<target>.rs, its output in $logs/<target>.log and its exit status in
# $logs/<target>.status.
fuzz_one() {
  local t scratch dict=()
  t="$(basename "$1" .rs)"
  cd "$(dirname "$1")/.." || return
  scratch="$(mktemp -d)"
  if [ -f "dict/$t.dict" ]; then dict=(-dict="dict/$t.dict"); fi
  cargo fuzz run -s none "$t" "$scratch" "corpus/$t" -- -max_total_time="$seconds" "${dict[@]}" > "$logs/$t.log" 2>&1
  echo $? > "$logs/$t.status"
  rm -rf "$scratch"
}
finished() {
  cat "$logs/$1.log"
  return "$(cat "$logs/$1.status")"
}
logs="$(mktemp -d)"
export -f fuzz_one
export logs seconds
targets=(net_stack/fuzz/fuzz_targets/*.rs renderer/fuzz/fuzz_targets/*.rs)
# One target to a core.
printf '%s\n' "${targets[@]}" | xargs -P "$(nproc)" -I{} bash -c 'fuzz_one "$1"' - {}
for t in "${targets[@]}"; do step "$(basename "$t" .rs)" finished "$(basename "$t" .rs)"; done
rm -rf "$logs"
report_close
