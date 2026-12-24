#!/usr/bin/env bash
# Assembles the package of one platform ($1: linux-x64, windows-x64 or macos-arm64) from its built binaries and the
# engine module compiled for it (directory $2), with the engine's stamp (directory $3), into $4/apiclient-<platform>-<revision>, with
# SHA256SUMS over its files, and prints the path to upload. A Linux or macOS package is uploaded as a .tar.gz,
# since an artifact's zip keeps no file modes. Each holds the host, its network process (the followed Chrome's
# root store compiled in), its renderer process and a run script
# (testing/ci/package: run.cmd on Windows, run.sh elsewhere); the Linux one also holds the AppArmor profile its
# sandbox needs where user namespaces are restricted (host/sandbox/apparmor).
set -eu
platform="$1" built="$2" engine="$3" outdir="$4"
root="$(cd "$(dirname "$0")/../.." && pwd)"
name="apiclient-$platform-$(git -C "$root" rev-parse --short=12 HEAD)"
pkg="$outdir/$name"
rm -rf "$pkg"
mkdir -p "$pkg"
cp "$built/qjs.cwasm" "$engine/qjs.mjs.build.json" "$pkg/"
case "$platform" in
  linux-*)
    cp "$built/apiclient-host" "$built/apiclient-net-process" "$built/apiclient-renderer-process" "$root/testing/ci/package/run.sh" "$pkg/"
    mkdir "$pkg/apparmor"
    cp "$root/host/sandbox/apparmor/apiclient-host" "$root/host/sandbox/apparmor/install.sh" "$pkg/apparmor/"
    chmod +x "$pkg/apiclient-host" "$pkg/apiclient-net-process" "$pkg/apiclient-renderer-process" "$pkg/run.sh" "$pkg/apparmor/install.sh" ;;
  macos-*)
    cp "$built/apiclient-host" "$built/apiclient-net-process" "$built/apiclient-renderer-process" "$root/testing/ci/package/run.sh" "$pkg/"
    chmod +x "$pkg/apiclient-host" "$pkg/apiclient-net-process" "$pkg/apiclient-renderer-process" "$pkg/run.sh" ;;
  windows-*)
    cp "$built/apiclient-host.exe" "$built/apiclient-net-process.exe" "$built/apiclient-renderer-process.exe" "$root/testing/ci/package/run.cmd" "$pkg/" ;;
  *)
    echo "package.sh: no platform $platform" >&2
    exit 2 ;;
esac
# The sums are written beside the package and moved in, so the list never names the file being written.
(cd "$pkg" && find . -type f ! -name SHA256SUMS | sed 's|^\./||' | LC_ALL=C sort | xargs sha256sum > "../$name.sums" \
  && mv "../$name.sums" SHA256SUMS)
case "$platform" in
  windows-*) echo "$pkg" ;;
  *) tar -czf "$pkg.tar.gz" -C "$outdir" "$name" && echo "$pkg.tar.gz" ;;
esac
