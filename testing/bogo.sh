#!/usr/bin/env bash
# Gate G1: BoringSSL's ssl/test/runner (BoGo) at the revision Chrome 155.0.8059.84 pins, against
# testing/native/bogo_shim.rs over apiclient-net-stack. Fetches the runner's sources (a sparse checkout of
# ssl/test and util/testresult), builds it with the Go toolchain its go.mod names (GOTOOLCHAIN=auto), builds the
# shim, and runs every test with testing/bogo_config.json. It prints the census: pass, fail, and skipped (the
# shim's exit 89, unimplemented, or a disabled test), and the JSON result is $dir/result.json.
#
#   testing/bogo.sh [<work directory>]
set -eu
BORINGSSL=b780f192ce515ed8ed358f6c0947bd7acce438b9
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
status=0
"$dir/runner.test" -shim-path "$CARGO_TARGET_DIR/debug/examples/bogo_shim" -allow-unimplemented \
  -shim-config "$here/bogo_config.json" -num-workers "${BOGO_WORKERS:-4}" -json-output "$dir/result.json" \
  > "$dir/runner.log" 2>&1 || status=$?
node -e '
  const t = require(process.argv[1]).tests, n = {};
  for (const v of Object.values(t)) n[v.actual] = (n[v.actual] || 0) + 1;
  console.log("BoGo at '"$BORINGSSL"': " + Object.keys(t).length + " tests: " + JSON.stringify(n));
  for (const [k, v] of Object.entries(t)) if (v.actual === "FAIL") console.log("FAIL " + k);
' "$dir/result.json"
exit $status
