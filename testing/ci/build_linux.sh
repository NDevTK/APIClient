#!/usr/bin/env bash
# The Linux runner's build of what a package holds, with the project's own build: `node engine/build.mjs release
# native-host` links the release WASM engine (engine/host/out/abi/qjs.wasm, the same file on every OS) and builds
# the release host, its network process and its renderer process beside it, with the module compiled for this platform (qjs.cwasm). Each artifact is checked as belonging to this revision
# and copied to the directory $2; the result file is $1 (testing/ci/report.sh).
set -u
out="$1" dest="$2"
cd "$(dirname "$0")/../.." || exit 2
. testing/ci/report.sh
report_open "$out" "linux build"
APICLIENT_REVISION="$(node engine/native_host.mjs --revision)" || exit 2
export APICLIENT_REVISION
built=engine/host/out
mkdir -p "$dest"

step "toolchain" bash -c 'clang --version | head -1; llvm-ar --version | grep -m1 version;
  engine/.work/emsdk/upstream/emscripten/emcc --version | head -1; rustc -vV; node --version; cmake --version | head -1;
  ninja --version'
# A runner that restricts unprivileged user namespaces gets the AppArmor profile a person's install carries
# (host/sandbox/apparmor) for the installed binaries, which the build's own fixture run starts, and for their
# copies in $dest, which the selftest starts.
if [ "$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = "1" ]; then
  step "apparmor profile" sudo bash host/sandbox/apparmor/install.sh "$PWD/$built/** $(cd "$dest" && pwd)/*"
fi
step "build" node engine/build.mjs release native-host
# The shipped binaries' graph enables no probe control (host/sandbox/Cargo.toml's `probe` feature).
step "no probe feature" bash -c 't="$(cd host && cargo tree --locked -e features -p apiclient-host \
  -p apiclient-net-process -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"'
# The stamp build.mjs writes beside the module at install names the commit and the assertion regime.
step "engine stamp" node -e '
  const s = require(process.argv[1]), head = process.argv[2];
  console.log(JSON.stringify(s));
  if (!head.startsWith(s.head) || s.assertRegime !== "release" || s.dirty.length !== 0 ||
      s.unasked.length !== 0)
    throw new Error("the installed module is not this revision'\''s clean release build");' \
  "$PWD/$built/abi/qjs.mjs.build.json" "$(git rev-parse HEAD)"
step "copy" cp "$built/abi/qjs.wasm" "$built/abi/qjs.cwasm" "$built/abi/qjs.mjs.build.json" "$built/apiclient-host" \
  "$built/apiclient-net-process" "$built/apiclient-renderer-process" "$dest/"
for b in apiclient-host apiclient-net-process; do
  step "$b --version" bash -c '[ "$("$1" --version)" = "$2 $3" ]' - "$dest/$b" "$b" "$APICLIENT_REVISION"
done
step "sandbox selftest" "$dest/apiclient-host" --sandbox-selftest --net-process "$dest/apiclient-net-process"
# The newest glibc symbol version the binaries need: the oldest glibc a system can run the package on.
step "glibc floor" bash -c 'objdump -T "$@" | grep -o "GLIBC_[0-9.]*" | sort -u -V | tail -1' - \
  "$dest/apiclient-host" "$dest/apiclient-net-process" "$dest/apiclient-renderer-process"
report_close
