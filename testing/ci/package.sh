#!/usr/bin/env bash
# Assembles the package of one platform ($1: linux-x64, windows-x64 or macos-arm64) from its built binaries
# (directory $2) and the WASM engine with its stamp (directory $3) into $4/apiclient-<platform>-<revision>, with
# SHA256SUMS over its files, and prints the path to upload. A Linux or macOS package is uploaded as a .tar.gz,
# since an artifact's zip keeps no file modes. Each holds the host and its network process; the Linux one also
# holds its run script (testing/ci/package/run.sh) and the AppArmor profile its sandbox needs where user
# namespaces are restricted (host/sandbox/apparmor).
set -eu
platform="$1" built="$2" engine="$3" outdir="$4"
root="$(cd "$(dirname "$0")/../.." && pwd)"
name="apiclient-$platform-$(git -C "$root" rev-parse --short=12 HEAD)"
pkg="$outdir/$name"
rm -rf "$pkg"
mkdir -p "$pkg"
cp "$engine/qjs.wasm" "$engine/qjs.mjs.build.json" "$pkg/"
case "$platform" in
  linux-*)
    cp "$built/apiclient-host" "$built/apiclient-net-process" "$root/testing/ci/package/run.sh" "$pkg/"
    mkdir "$pkg/apparmor"
    cp "$root/host/sandbox/apparmor/apiclient-host" "$root/host/sandbox/apparmor/install.sh" "$pkg/apparmor/"
    chmod +x "$pkg/apiclient-host" "$pkg/apiclient-net-process" "$pkg/run.sh" "$pkg/apparmor/install.sh" ;;
  macos-*)
    cp "$built/apiclient-host" "$built/apiclient-net-process" "$pkg/"
    chmod +x "$pkg/apiclient-host" "$pkg/apiclient-net-process" ;;
  windows-*)
    cp "$built/apiclient-host.exe" "$built/apiclient-net-process.exe" "$pkg/" ;;
  *)
    echo "package.sh: no platform $platform" >&2
    exit 2 ;;
esac
(cd "$pkg" && find . -type f ! -name SHA256SUMS | sed 's|^\./||' | LC_ALL=C sort | xargs sha256sum > SHA256SUMS.tmp \
  && mv SHA256SUMS.tmp SHA256SUMS)
case "$platform" in
  windows-*) echo "$pkg" ;;
  *) tar -czf "$pkg.tar.gz" -C "$outdir" "$name" && echo "$pkg.tar.gz" ;;
esac
