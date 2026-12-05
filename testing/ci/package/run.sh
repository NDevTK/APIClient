#!/bin/sh
# Opens the APIClient browser's window on a seed address, from the files beside this script:
#   ./run.sh https://example.com/ [more apiclient-host options]
# The object store (the compiled engine) and the profile are kept in $APICLIENT_DATA, by default
# ${XDG_DATA_HOME:-~/.local/share}/apiclient. The network process trusts the system's CA bundle, or the PEM file
# $APICLIENT_CA_BUNDLE names.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ $# -lt 1 ]; then
  echo "usage: $0 <seed address> [apiclient-host options]" >&2
  exit 2
fi
seed=$1
shift
data=${APICLIENT_DATA:-${XDG_DATA_HOME:-$HOME/.local/share}/apiclient}
ca=${APICLIENT_CA_BUNDLE:-}
if [ -z "$ca" ]; then
  for f in /etc/ssl/certs/ca-certificates.crt /etc/pki/tls/certs/ca-bundle.crt; do
    if [ -f "$f" ]; then ca=$f; break; fi
  done
fi
if [ -z "$ca" ]; then
  echo "$0: no system CA bundle at /etc/ssl/certs/ca-certificates.crt or /etc/pki/tls/certs/ca-bundle.crt;" \
       "name a PEM file with APICLIENT_CA_BUNDLE" >&2
  exit 1
fi
mkdir -p "$data/store" "$data/profile"
exec "$here/apiclient-host" --engine "$here/qjs.wasm" --store "$data/store" --user-data-dir "$data/profile" \
  --net-process "$here/apiclient-net-process" --ca-bundle "$ca" --window --seed "$seed" "$@"
