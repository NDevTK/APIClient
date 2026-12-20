#!/bin/sh
# Opens the APIClient browser's window on a seed address, from the files beside this script:
#   ./run.sh https://example.com/ [more apiclient-host options]
# The object store (the compiled engine) and the profile are kept in $APICLIENT_DATA, by default
# ~/Library/Application Support/APIClient on macOS and ${XDG_DATA_HOME:-~/.local/share}/apiclient elsewhere.
# The network process trusts the followed Chrome's root store, compiled in, and the roots in the PEM file
# $APICLIENT_CA_BUNDLE names, if set, such as a TLS-intercepting proxy's CA, as Chrome's enterprise policy adds one.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ $# -lt 1 ]; then
  echo "usage: $0 <seed address> [apiclient-host options]" >&2
  exit 2
fi
seed=$1
shift
if [ "$(uname -s)" = Darwin ]; then
  data=${APICLIENT_DATA:-$HOME/Library/Application Support/APIClient}
else
  data=${APICLIENT_DATA:-${XDG_DATA_HOME:-$HOME/.local/share}/apiclient}
fi
set -- ${APICLIENT_CA_BUNDLE:+--additional-trust-anchors "$APICLIENT_CA_BUNDLE"} "$@"
mkdir -p "$data/store" "$data/profile"
exec "$here/apiclient-host" --engine "$here/qjs.wasm" --store "$data/store" --user-data-dir "$data/profile" \
  --net-process "$here/apiclient-net-process" --window --seed "$seed" "$@"
