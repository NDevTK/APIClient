#!/usr/bin/env bash
# Assembles the package of one platform ($1: linux-x64, windows-x64 or macos-arm64) from its built binaries
# (directory $2), as the directory $3/apiclient-<platform> in one file beside it, whose path it prints: a .zip for Windows, and
# a .tar.gz elsewhere, which keeps file modes. The name has no revision, so that its address stays the same (testing/ci/release.mjs);
# the file REVISION in it says it. Each holds the host, its network process (the followed Chrome's
# root store compiled in), its renderer process and a run script
# (testing/ci/package: run.cmd on Windows, run.sh elsewhere); the Linux one also holds the AppArmor profile its
# sandbox needs where user namespaces are restricted (host/sandbox/apparmor), and what the desktop's menu asks for. With them go the licenses of the works in them.
set -eu
platform="$1" built="$2" outdir="$3"
root="$(cd "$(dirname "$0")/../.." && pwd)"
name="apiclient-$platform"
pkg="$outdir/$name"
rm -rf "$pkg"
mkdir -p "$pkg"
cp "$root/LICENSE" "$root/THIRD_PARTY_LICENSES.md" "$pkg/"
git -C "$root" rev-parse HEAD > "$pkg/REVISION"
case "$platform" in
  linux-*)
    cp "$built/apiclient-host" "$built/apiclient-net-process" "$built/apiclient-renderer-process" "$root/testing/ci/package/run.sh" "$pkg/"
    mkdir "$pkg/apparmor" "$pkg/menu"
    cp "$root/testing/ci/package/menu/install.sh" "$root/testing/ci/package/menu/apiclient.desktop" "$root/testing/ci/package/menu/apiclient.svg" "$pkg/menu/"
    cp "$root/host/sandbox/apparmor/apiclient-host" "$root/host/sandbox/apparmor/install.sh" "$pkg/apparmor/"
    chmod +x "$pkg/apiclient-host" "$pkg/apiclient-net-process" "$pkg/apiclient-renderer-process" "$pkg/run.sh" "$pkg/apparmor/install.sh" "$pkg/menu/install.sh"
    # The lines of the source are three quarters of an ELF program, where the other systems have them in files of their own. Names stay.
    strip --strip-debug "$pkg/apiclient-host" "$pkg/apiclient-net-process" "$pkg/apiclient-renderer-process" ;;
  macos-*)
    cp "$built/apiclient-host" "$built/apiclient-net-process" "$built/apiclient-renderer-process" "$root/testing/ci/package/run.sh" "$pkg/"
    chmod +x "$pkg/apiclient-host" "$pkg/apiclient-net-process" "$pkg/apiclient-renderer-process" "$pkg/run.sh" ;;
  windows-*)
    cp "$built/apiclient-host.exe" "$built/apiclient-net-process.exe" "$built/apiclient-renderer-process.exe" "$root/testing/ci/package/run.cmd" "$pkg/" ;;
  *)
    echo "package.sh: no platform $platform" >&2
    exit 2 ;;
esac
case "$platform" in
  windows-*) (cd "$outdir" && zip -q -r "$name.zip" "$name") && echo "$pkg.zip" ;;
  *) tar -czf "$pkg.tar.gz" -C "$outdir" "$name" && echo "$pkg.tar.gz" ;;
esac
