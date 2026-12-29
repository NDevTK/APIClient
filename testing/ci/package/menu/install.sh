#!/bin/sh
# Puts the browser of the package this lies in, with its icon, in the menu of the person who runs it: apiclient.desktop and apiclient.svg in
# ${XDG_DATA_HOME:-~/.local/share}. The entry names the package's directory, so after a move this is to be run again. `remove` takes both away.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
to=${XDG_DATA_HOME:-$HOME/.local/share}
entry=$to/applications/apiclient.desktop
icon=$to/icons/hicolor/scalable/apps/apiclient.svg
if [ "${1:-}" = remove ]; then
  rm -f "$entry" "$icon"
else
  package=$(dirname "$here")
  # What the entry's Exec key, or sed below, would read as something else.
  case "$package" in
    *[\"\`\$\\%\|\&]*) echo "$0: move the package to a directory without any of \" \` \$ \\ % | & in its path: $package" >&2; exit 2 ;;
  esac
  mkdir -p "$(dirname "$entry")" "$(dirname "$icon")"
  cp "$here/apiclient.svg" "$icon"
  sed "s|@DIR@|$package|" "$here/apiclient.desktop" > "$entry"
fi
if command -v update-desktop-database > /dev/null; then update-desktop-database "$to/applications"; fi
