#!/bin/sh
# Opens the APIClient browser's window on a seed address, from the files beside this script:
#   ./run.sh https://example.com/ [more apiclient-host options]
# The object store (the compiled engine) and the profile are kept in $APICLIENT_DATA, by default
# ~/Library/Application Support/APIClient on macOS and ${XDG_DATA_HOME:-~/.local/share}/apiclient elsewhere.
# The network process trusts the followed Chrome's root store (chrome-root-store.pem), or the PEM file
# $APICLIENT_CA_BUNDLE names, such as one holding a TLS-intercepting proxy's CA.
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
ca=${APICLIENT_CA_BUNDLE:-$here/chrome-root-store.pem}
mkdir -p "$data/store" "$data/profile"
exec "$here/apiclient-host" --engine "$here/qjs.wasm" --store "$data/store" --user-data-dir "$data/profile" \
  --net-process "$here/apiclient-net-process" --ca-bundle "$ca" --window --seed "$seed" "$@"
