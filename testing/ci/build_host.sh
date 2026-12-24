#!/usr/bin/env bash
# A Windows or macOS runner's build of what its package holds: the release host, its network process and its renderer
# process. The binaries are checked as belonging to this revision, the host's engine role is started under this
# OS's sandbox, and both are copied to the directory $2 with the engine module of $3 (qjs.wasm, the same file on every
# OS) compiled for this one, which the host is built to run; the result file is $1 (testing/ci/report.sh).
set -u
out="$1" dest="$2" engine="$3"
cd "$(dirname "$0")/../../host" || exit 2
. ../testing/ci/report.sh
report_open "$out" "$(uname -s) host build"
APICLIENT_REVISION="$(node ../engine/native_host.mjs --revision)" || exit 2
export APICLIENT_REVISION
exe=""
[ "${RUNNER_OS:-}" = "Windows" ] && exe=".exe"
mkdir -p "$dest"

step "toolchain" rustc -vV
# The packages of the step after it are named too, so the dependencies' features resolve alike and wasmtime is compiled once.
step "engine compiler" cargo build --locked --release -p apiclient-host -p apiclient-net-process -p apiclient-engine \
  --bin compile-engine
step "engine module" bash -c '"$1" "$2/qjs.wasm" "$3/store" "$3/qjs.cwasm" > "$3/module" && cat "$3/module"' - \
  "target/release/compile-engine$exe" "$engine" "$dest"
APICLIENT_ENGINE_MODULE="$(tr -d '\r\n' < "$dest/module")"
export APICLIENT_ENGINE_MODULE
rm -rf "$dest/module" "$dest/store"
step "build" cargo build --locked --release -p apiclient-host -p apiclient-net-process
# The shipped binaries' graph enables no probe control (host/sandbox/Cargo.toml's `probe` feature).
step "no probe feature" bash -c 't="$(cargo tree --locked -e features -p apiclient-host -p apiclient-net-process \
  -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"'
# A workspace of its own, whose lock a crate of renderer/ may change.
RENDERER_REVISION="$(node ../engine/native_host.mjs --revision renderer)" || exit 2
step "build of the renderer process" env -C ../renderer_process APICLIENT_REVISION="$RENDERER_REVISION" cargo build --release
step "copy" cp "target/release/apiclient-host$exe" "target/release/apiclient-net-process$exe" \
  "../renderer_process/target/release/apiclient-renderer-process$exe" "$dest/"
step "apiclient-renderer-process --version" bash -c '[ "$("$1" --version | tr -d "\r")" = "apiclient-renderer-process $2" ]' - \
  "$dest/apiclient-renderer-process$exe" "$RENDERER_REVISION"
for b in apiclient-host apiclient-net-process; do
  step "$b --version" bash -c '[ "$("$1" --version | tr -d "\r")" = "$2 $3" ]' - "$dest/$b$exe" "$b" \
    "$APICLIENT_REVISION"
done
step "sandbox selftest" "$dest/apiclient-host$exe" --sandbox-selftest --net-process "$dest/apiclient-net-process$exe"
report_close
