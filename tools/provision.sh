#!/bin/bash
# Provision a fresh container for this repository: the toolchains a build needs and what a live run needs.
# The cloud environment's setup script runs it as root; every step checks its own result first, so running it
# again changes nothing. A step that cannot be met exits nonzero and names itself.
#
#   bash tools/provision.sh
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

step() { echo "[provision] $*"; }

# 1. Node packages, exactly as the lockfile states (tools/ and renderer/idl parse with them).
if [ ! -d node_modules/@babel/parser ]; then
  step "npm ci"
  npm ci --no-audit --no-fund
  npm cache clean --force >/dev/null 2>&1
fi

# 2. System packages: certutil for the browser's trust store, unzip for Chrome.
need=()
command -v certutil >/dev/null 2>&1 || need+=(libnss3-tools)
command -v unzip >/dev/null 2>&1 || need+=(unzip)
if [ ${#need[@]} -gt 0 ]; then
  step "apt-get install ${need[*]}"
  apt-get update -qq
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "${need[@]}"
fi

# 3. The Rust toolchain that rust-toolchain.toml names, and no other release: the machine's own `stable` is an older one, and each
#    release that this repository leaves behind is most of a gigabyte. A nightly stays (heap/ runs under Miri with it).
rustup toolchain install
rust=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
[ -n "$rust" ] || { step "REFUSING: rust-toolchain.toml names no channel"; exit 1; }
rustup default "$rust"
rustup toolchain list | awk '{print $1}' | while read -r t; do
  case "$t" in "$rust"-*) ;; stable-* | [0-9]*) step "deleting Rust $t"; rustup toolchain uninstall "$t" ;; esac
done

# 4. Chrome for Testing, the followed version and current stable, the unprivileged account its sandbox runs under,
#    and the agent proxy's CA in the store that browser reads.
bash testing/chrome_for_testing_setup.sh
id chromerun >/dev/null 2>&1 || { step "useradd chromerun"; useradd -m chromerun; }
bash testing/browser_ca_setup.sh

# 5. test262, the corpus renderer/js/examples/test262.rs reads, at the commit the submodule pins, from Chromium's mirror.
if [ -z "$(ls -A testing/test262 2>/dev/null)" ]; then
  step "test262 submodule"
  git -c url."https://chromium.googlesource.com/external/github.com/tc39/test262".insteadOf=https://github.com/tc39/test262 \
      -c submodule."testing/test262".update=checkout submodule update --init --depth 1 testing/test262
fi

# 6. This checkout: the tracked pre-push hook tools/publish.mjs requires, and lane worktrees kept out of status.
git config core.hooksPath "$ROOT/tools/githooks"
grep -qxF '.claude/worktrees/' .git/info/exclude 2>/dev/null || echo '.claude/worktrees/' >> .git/info/exclude

step "done: $(rustc --version), node $(node --version)"
