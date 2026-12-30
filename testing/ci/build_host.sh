#!/usr/bin/env bash
# A runner's build of what its package holds: the release host, its network process and its renderer process. Each is checked as
# belonging to this revision, the host's engine role is started under this OS's sandbox, and all three are copied to the directory
# $2; the result file is $1 (testing/ci/report.sh). $3 is the compiler's profile (testing/ci/profile.mjs): without one the programs are built as
# well, and a tenth slower, which the result says.
set -u
out="$1" dest="$2" profile="${3:-}"
cd "$(dirname "$0")/../.." || exit 2
. testing/ci/report.sh
report_open "$out" "$(uname -s) host build"
APICLIENT_REVISION="$(node tools/host_build.mjs --revision)" || exit 2
export APICLIENT_REVISION
exe=""
[ "${RUNNER_OS:-}" = "Windows" ] && exe=".exe"
mkdir -p "$dest"

step "toolchain" rustc -vV
# A runner that restricts unprivileged user namespaces gets the AppArmor profile a person's install carries
# (host/sandbox/apparmor), for the copies that the selftest starts.
if [ "$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = "1" ]; then
  step "apparmor profile" sudo bash host/sandbox/apparmor/install.sh "$(cd "$dest" && pwd)/*"
fi
programs=(cargo build --locked --release -p apiclient-host -p apiclient-net-process -p apiclient-renderer-process)
# Whether the programs were built by the profile. One that the compiler refuses, or that it ends by, is as none.
by_the_profile() {
  [ -f "$profile" ] || { echo "none was made in this run"; return 1; }
  [ -z "$exe" ] || profile="$(cygpath -w "$profile")"
  rustc -O testing/ci/same_names.rs -o "$RUNNER_TEMP/same_names$exe" \
    && RUSTC_WRAPPER="$RUNNER_TEMP/same_names$exe" RUSTFLAGS="-Cprofile-use=$profile" "${programs[@]}"
}
said="$(mktemp)"
if by_the_profile > "$said" 2>&1; then
  echo "Built by the profile of this run." >> "$out"
else
  { echo "Built without a profile:"; tail -n 20 "$said"; } >> "$out"
  step "build" "${programs[@]}"
fi
# The shipped binaries' graph enables no probe control (host/sandbox/Cargo.toml's `probe` feature).
step "no probe feature" bash -c 't="$(cargo tree --locked -e features -p apiclient-host \
  -p apiclient-net-process -p apiclient-renderer-process \
  -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"'
step "copy" cp "target/release/apiclient-host$exe" "target/release/apiclient-net-process$exe" \
  "target/release/apiclient-renderer-process$exe" "$dest/"
for b in apiclient-host apiclient-net-process apiclient-renderer-process; do
  step "$b --version" bash -c '[ "$("$1" --version | tr -d "\r")" = "$2 $3" ]' - "$dest/$b$exe" "$b" \
    "$APICLIENT_REVISION"
done
step "sandbox selftest" "$dest/apiclient-host$exe" --sandbox-selftest --net-process "$dest/apiclient-net-process$exe"
# The newest glibc symbol version the programs need: the oldest glibc a system can run the package on.
[ "${RUNNER_OS:-}" = "Linux" ] && step "glibc floor" bash -c 'objdump -T "$@" | grep -o "GLIBC_[0-9.]*" | sort -u -V | tail -1' - \
  "$dest/apiclient-host" "$dest/apiclient-net-process" "$dest/apiclient-renderer-process"
report_close
