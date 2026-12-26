#!/usr/bin/env bash
# The constant-time check of crypto/ and host/net_stack's crypto (docs/net-stack-design.md §2): Valgrind's Memcheck over the release
# build of testing/native/crypto_constant_time.rs, the shipped codegen. The armed control's branch on a secret byte must
# be reported, and each primitive with its secrets marked must report nothing.
#
#   testing/net_stack_constant_time.sh
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
cd "$here/.."
cargo build --locked --release -p apiclient-net-stack --example crypto_constant_time
bin="${CARGO_TARGET_DIR:-target}/release/examples/crypto_constant_time"
status=0
valgrind -q --error-exitcode=99 "$bin" control || status=$?
if [ "$status" -ne 99 ]; then
  echo "the control's branch on a secret byte exited $status, not Memcheck's 99: the marking is not armed" >&2
  exit 1
fi
for mode in decap aes chacha ec; do
  valgrind -q --error-exitcode=99 "$bin" "$mode"
  echo "$mode: no branch or address depends on a secret"
done
