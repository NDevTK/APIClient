#!/usr/bin/env bash
# Gate G3 for host/net_stack: fetches the Wycheproof, NIST ACVP and BoringSSL vector files src/vectors.rs reads,
# at pinned commits, and NIST CAVP's SHAVS archive, checks each against testing/net_stack_vectors.sha256, and
# runs the ignored vector tests on them. A file whose digest differs stops the run before any test. The tests
# print each file's census.
#
#   testing/net_stack_vectors.sh [<cache directory>]
set -eu
WYCHEPROOF=c0cfeee0654850a5f407628a00381e6e685227cd   # C2SP/wycheproof main, 2026-12-06
ACVP=c719d09ba78c58c8a2083f0967c23fafb2e088bc         # usnistgov/ACVP-Server master, 2026-12-06
BORINGSSL=7968531b8f882e3ab4c38fac8d8674231f40442e    # Chrome 159.0.8154.112's DEPS boringssl_revision
here="$(cd "$(dirname "$0")" && pwd)"
dir="${1:-${TMPDIR:-/tmp}/net-stack-vectors}"
while read -r digest path; do
  mkdir -p "$(dirname "$dir/$path")"
  [ -f "$dir/$path" ] && echo "$digest  $dir/$path" | sha256sum -c --quiet - 2>/dev/null && continue
  case "$path" in
    wycheproof/*) url="https://raw.githubusercontent.com/C2SP/wycheproof/$WYCHEPROOF/testvectors_v1/${path#wycheproof/}" ;;
    acvp/*) name="${path#acvp/}"; url="https://raw.githubusercontent.com/usnistgov/ACVP-Server/$ACVP/gen-val/json-files/${name%.json}/internalProjection.json" ;;
    cavp/*) url="https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/shs/${path#cavp/}" ;;
    boringssl/*) url="https://raw.githubusercontent.com/google/boringssl/$BORINGSSL/${path#boringssl/}" ;;
  esac
  curl -sSf -o "$dir/$path" "$url"
  echo "$digest  $dir/$path" | sha256sum -c --quiet -
done < "$here/net_stack_vectors.sha256"
unzip -oq "$dir/cavp/shabytetestvectors.zip" -d "$dir/cavp"
cd "$here/../host"
APICLIENT_REVISION="$(node ../engine/native_host.mjs --revision)"
export APICLIENT_REVISION
NET_STACK_VECTORS="$dir" cargo test --locked --release -p apiclient-net-stack -- --ignored --nocapture vectors::
