#!/usr/bin/env bash
# Installs apiclient-host (beside this script) as /etc/apparmor.d/apiclient-host for the binaries named by the
# AppArmor path pattern $1 (for a build tree, e.g. '/home/me/APIClient/host/target/host-dev/**'), and loads it.
# Needs root. Only systems that restrict unprivileged user namespaces need it; elsewhere it changes nothing.
set -eu
pattern="$1"
case "$pattern" in
  /*) ;;
  *) echo "install.sh: the path pattern must be absolute: $pattern" >&2; exit 2 ;;
esac
here="$(cd "$(dirname "$0")" && pwd)"
sed "s|^@{APICLIENT_HOST}=.*|@{APICLIENT_HOST}=$pattern|" "$here/apiclient-host" > /etc/apparmor.d/apiclient-host
apparmor_parser -r /etc/apparmor.d/apiclient-host
