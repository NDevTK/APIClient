# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 277234e2a1352e139dfbe03a8c453f1870f1f7fd
run: https://github.com/NDevTK/APIClient/actions/runs/52445088162 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 0
```
rustc 1.101.0 (4fe83d837 2026-12-22)
binary: rustc
commit-hash: 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25
commit-date: 2026-12-22
host: x86_64-unknown-linux-gnu
release: 1.101.0
LLVM version: 23.1.8
```

## clippy (probe)
command: cargo clippy --locked -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 101
seconds: 1
```
    Updating crates.io index
error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```
reasons:
```
1-    Updating crates.io index
2:error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
3-help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```

## apparmor profile
command: sudo bash host/sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/target/debug/** /home/runner/work/APIClient/APIClient/out/**
exit: 0
seconds: 0
```
```

## windows
command: xvfb-run -a -s -screen 0 1280x800x24 cargo test --locked -p apiclient-window --test system
exit: 101
seconds: 1
```
error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```
reasons:
```
1:error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
2-help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 101
seconds: 0
```
error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```
reasons:
```
1:error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
2-help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```

## font process
command: cargo test --locked -p apiclient-fonts --no-fail-fast
exit: 101
seconds: 0
```
error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```
reasons:
```
1:error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
2-help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```

## cookie process
command: cargo test --locked -p apiclient-cookies --no-fail-fast
exit: 101
seconds: 0
```
error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```
reasons:
```
1:error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
2-help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 101
seconds: 0
```
error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```
reasons:
```
1:error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
2-help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 101
seconds: 0
```
error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```
reasons:
```
1:error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
2-help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```

## renderer process
command: bash -c cargo build --locked -p apiclient-host -p apiclient-net-process \
  && cargo test --locked -p apiclient-renderer-process
exit: 101
seconds: 0
```
error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```
reasons:
```
1:error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
2-help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
```

## page alone
command: bash -c node tools/host_build.mjs dev && node testing/page_alone_native.mjs --host out/apiclient-host
exit: 1
seconds: 3
```
[host-build] cargo build -p apiclient-host -p apiclient-net-process -p apiclient-renderer-process
error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:79
  if (c.error || c.status !== 0) throw new Error(`[host-build] cargo build ended ${c.error?.message ?? c.status}`);
                                       ^

Error: [host-build] cargo build ended 101
    at build (file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:79:40)
    at buildPrograms (file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:98:31)
    at file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:116:93
    at ModuleJob.run (node:internal/modules/esm/module_job:561:25)
    at async node:internal/modules/esm/loader:647:26
    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:101:5)

Node.js v24.24.0
```
reasons:
```
1-[host-build] cargo build -p apiclient-host -p apiclient-net-process -p apiclient-renderer-process
2:error: cannot update the lock file /home/runner/work/APIClient/APIClient/Cargo.lock because --locked was passed to prevent this
3-help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.
4-file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:79
5-  if (c.error || c.status !== 0) throw new Error(`[host-build] cargo build ended ${c.error?.message ?? c.status}`);
6-                                       ^
7-
8-Error: [host-build] cargo build ended 101
9-    at build (file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:79:40)
10-    at buildPrograms (file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:98:31)
11-    at file:///home/runner/work/APIClient/APIClient/tools/host_build.mjs:116:93
12-    at ModuleJob.run (node:internal/modules/esm/module_job:561:25)
13-    at async node:internal/modules/esm/loader:647:26
14-    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:101:5)
15-
16-Node.js v24.24.0
```

red steps: 9
