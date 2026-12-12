#!/usr/bin/env bash
# The bounded CI smoke of host/net_stack's fuzz targets (host/net_stack/fuzz): each target built with cargo-fuzz
# (libFuzzer coverage, debug assertions on, no sanitizer, so the pinned stable toolchain builds it) and run for
# $2 seconds from its checked-in corpus, new inputs going to a scratch directory so the corpus stays as checked
# in. A crash leaves its input in fuzz/artifacts/<target>, quoted in the step's output. The result file is $1.
# The stack's build script names its artifacts by the source revision (host/build_revision.rs), so it is set here.
set -u
out="$1" seconds="$2"
cd "$(dirname "$0")/../../host/net_stack/fuzz" || exit 2
APICLIENT_REVISION="$(node ../../../engine/native_host.mjs --revision)" || exit 2
export APICLIENT_REVISION
. ../../../testing/ci/report.sh
report_open "$out" "net_stack fuzz smoke"
step "cargo-fuzz" cargo install cargo-fuzz --version 0.13.2 --locked
for target in fuzz_targets/*.rs; do
  t="$(basename "$target" .rs)"
  scratch="$(mktemp -d)"
  step "$t" cargo fuzz run -s none "$t" "$scratch" "corpus/$t" -- -max_total_time="$seconds"
  rm -rf "$scratch"
done
report_close
