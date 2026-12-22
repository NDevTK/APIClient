#!/usr/bin/env bash
# Gate G1: BoringSSL's ssl/test/runner (BoGo) at the revision Chrome 159.0.8154.112 pins, against
# testing/native/bogo_shim.rs over apiclient-net-stack. Fetches the runner's sources (a sparse checkout of
# ssl/test and util/testresult), builds it with the Go toolchain its go.mod names (GOTOOLCHAIN=auto), builds the
# shim, and runs every test with testing/bogo_config.json, then the tests the config disables on their own. It
# prints the census of each run: pass, fail, and skip (the shim's exit 89), with the skips by the reason the shim
# gave and the failures by name, and names any disabled test that passes, whose pattern excludes more than its
# reason covers. The JSON results are $dir/result.json and $dir/disabled.json.
#
#   testing/bogo.sh [<work directory>]
set -eu
BORINGSSL=7968531b8f882e3ab4c38fac8d8674231f40442e
here="$(cd "$(dirname "$0")" && pwd)"
dir="${1:-${TMPDIR:-/tmp}/net-stack-bogo}"
mkdir -p "$dir"
if [ ! -d "$dir/boringssl" ]; then
  git clone -q --filter=blob:none --no-checkout https://boringssl.googlesource.com/boringssl "$dir/boringssl"
  git -C "$dir/boringssl" sparse-checkout set ssl/test util/testresult go.mod go.sum
fi
git -C "$dir/boringssl" checkout -q "$BORINGSSL"
export GOPATH="$dir/go" GOMODCACHE="$dir/go/mod" GOCACHE="$dir/go/cache" GOTOOLCHAIN=auto
(cd "$dir/boringssl/ssl/test/runner" && go test -c -o "$dir/runner.test" .)
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$dir/target}"
APICLIENT_REVISION="$(node "$here/../engine/native_host.mjs" --revision)"
export APICLIENT_REVISION
(cd "$here/../host" && cargo build --locked -p apiclient-net-stack --example bogo_shim)
cd "$dir/boringssl/ssl/test/runner"
census='
  const [file, log, what] = process.argv.slice(1), t = require(file).tests, n = {};
  for (const v of Object.values(t)) n[v.actual] = (n[v.actual] || 0) + 1;
  console.log("BoGo at '"$BORINGSSL"': " + Object.keys(t).length + " " + what + ": " + JSON.stringify(n));
  const why = {};
  for (const l of require("fs").readFileSync(log, "utf8").split("\n")) if (l) why[l] = (why[l] || 0) + 1;
  for (const [k, v] of Object.entries(why).sort((a, b) => b[1] - a[1])) console.log("  skip " + v + ": " + k);
  for (const [k, v] of Object.entries(t)) {
    if (v.actual === "FAIL" && what === "tests") console.log("FAIL " + k);
    if (v.actual === "PASS" && what !== "tests") console.log("disabled but PASS " + k);
  }'
run() {
  : > "$dir/$1-unimplemented.log"
  BOGO_UNIMPLEMENTED_LOG="$dir/$1-unimplemented.log" "$dir/runner.test" \
    -shim-path "$CARGO_TARGET_DIR/debug/examples/bogo_shim" -allow-unimplemented \
    -shim-config "$here/bogo_config.json" -num-workers "${BOGO_WORKERS:-4}" -json-output "$dir/$1.json" "${@:2}" \
    > "$dir/$1.log" 2>&1
}
status=0
run result || status=$?
node -e "$census" "$dir/result.json" "$dir/result-unimplemented.log" tests
patterns="$(node -e 'console.log(Object.keys(require(process.argv[1]).DisabledTests).join(";"))' "$here/bogo_config.json")"
# A disabled test fails or skips for the reason its pattern states; the run's status is not the gate's.
run disabled -include-disabled -test "$patterns" || true
node -e "$census" "$dir/disabled.json" "$dir/disabled-unimplemented.log" "tests disabled by bogo_config.json"
exit $status
