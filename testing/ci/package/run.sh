#!/bin/sh
# Opens the APIClient browser's window, on an address or for one to be written, from the files beside this script:
#   ./run.sh [https://example.com/ [more apiclient-host options]]
# The profile is kept in $APICLIENT_DATA, by default
# ~/Library/Application Support/APIClient on macOS and ${XDG_DATA_HOME:-~/.local/share}/apiclient elsewhere.
# The network process trusts the followed Chrome's root store, compiled in, and the roots in the PEM file
# $APICLIENT_CA_BUNDLE names, if set, such as a TLS-intercepting proxy's CA, as Chrome's enterprise policy adds one.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ $# -gt 0 ]; then
  seed=$1
  shift
  set -- --seed "$seed" "$@"
fi
if [ "$(uname -s)" = Darwin ]; then
  data=${APICLIENT_DATA:-$HOME/Library/Application Support/APIClient}
else
  data=${APICLIENT_DATA:-${XDG_DATA_HOME:-$HOME/.local/share}/apiclient}
fi
set -- ${APICLIENT_CA_BUNDLE:+--additional-trust-anchors "$APICLIENT_CA_BUNDLE"} "$@"
mkdir -p "$data/profile"
exec "$here/apiclient-host" --user-data-dir "$data/profile" --window "$@"
