#!/usr/bin/env bash
# The ML-KEM-768 port's constant-time check (docs/net-stack-design.md §2): Valgrind's Memcheck over the release
# build of testing/native/mlkem_constant_time.rs, the shipped codegen. The armed control's branch on a secret byte
# must be reported, and decapsulation with the whole decapsulation key secret must report nothing.
#
#   testing/net_stack_constant_time.sh
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
cd "$here/../host"
APICLIENT_REVISION="$(node ../engine/native_host.mjs --revision)"
export APICLIENT_REVISION
cargo build --locked --release -p apiclient-net-stack --example mlkem_constant_time
bin="${CARGO_TARGET_DIR:-target}/release/examples/mlkem_constant_time"
status=0
valgrind -q --error-exitcode=99 "$bin" control || status=$?
if [ "$status" -ne 99 ]; then
  echo "the control's branch on a secret byte exited $status, not Memcheck's 99: the marking is not armed" >&2
  exit 1
fi
valgrind -q --error-exitcode=99 "$bin" decap
echo "ML-KEM-768 decapsulation: no branch or address depends on the decapsulation key"
