# host matrix
runner: macOS ARM64 (macos26 20261123.0526.1)
revision: 274efe0bc4685088e50c360239a580133f66d1e9
run: https://github.com/NDevTK/APIClient/actions/runs/46188245664 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 0
```
rustc 1.97.0 (2d8144b78 2026-07-07)
binary: rustc
commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3
commit-date: 2026-07-07
host: aarch64-apple-darwin
release: 1.97.0
LLVM version: 22.1.6
```

## fmt
command: cargo fmt --check
exit: 0
seconds: 1
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --exclude apiclient-net-process --all-targets -- -D warnings
exit: 101
seconds: 48
```
    Checking apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
    Checking url v2.5.8
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
error[E0433]: cannot find module or crate `backend` in this scope
  --> sandbox/src/lib.rs:48:18
   |
48 |     let (a, b) = backend::stream_pair();
   |                  ^^^^^^^ use of unresolved module or unlinked crate `backend`
   |
   = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:109:19
    |
109 |         Sandboxed(backend::spawn(spec))
    |                   ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:137:18
    |
137 |     let stream = backend::lockdown(role, read);
    |                  ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:154:9
    |
154 |         backend::seal(self.role);
    |         ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:163:9
    |
163 |         backend::attempt_exec();
    |         ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:171:5
    |
171 |     backend::enter_reaper_if_requested();
    |     ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
  --> sandbox/src/lib.rs:41:20
   |
41 | pub struct Channel(backend::Stream);
   |                    ^^^^^^^ use of unresolved module or unlinked crate `backend`
   |
   = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
  --> sandbox/src/lib.rs:44:21
   |
44 | pub struct ChildEnd(backend::Stream);
   |                     ^^^^^^^ use of unresolved module or unlinked crate `backend`
   |
   = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:103:22
    |
103 | pub struct Sandboxed(backend::Process);
    |                      ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

For more information about this error, try `rustc --explain E0433`.
error: could not compile `apiclient-sandbox` (lib) due to 9 previous errors
warning: build failed, waiting for other jobs to finish...
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process
exit: 101
seconds: 94
```
   Compiling wasmtime-environ v51.0.0
   Compiling form_urlencoded v1.2.3
   Compiling idna v1.1.0
   Compiling crossbeam-deque v0.8.8
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
error[E0433]: cannot find module or crate `backend` in this scope
  --> sandbox/src/lib.rs:48:18
   |
48 |     let (a, b) = backend::stream_pair();
   |                  ^^^^^^^ use of unresolved module or unlinked crate `backend`
   |
   = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:109:19
    |
109 |         Sandboxed(backend::spawn(spec))
    |                   ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:137:18
    |
137 |     let stream = backend::lockdown(role, read);
    |                  ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:154:9
    |
154 |         backend::seal(self.role);
    |         ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:163:9
    |
163 |         backend::attempt_exec();
    |         ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:171:5
    |
171 |     backend::enter_reaper_if_requested();
    |     ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
  --> sandbox/src/lib.rs:41:20
   |
41 | pub struct Channel(backend::Stream);
   |                    ^^^^^^^ use of unresolved module or unlinked crate `backend`
   |
   = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
  --> sandbox/src/lib.rs:44:21
   |
44 | pub struct ChildEnd(backend::Stream);
   |                     ^^^^^^^ use of unresolved module or unlinked crate `backend`
   |
   = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:103:22
    |
103 | pub struct Sandboxed(backend::Process);
    |                      ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

For more information about this error, try `rustc --explain E0433`.
error: could not compile `apiclient-sandbox` (lib) due to 9 previous errors
warning: build failed, waiting for other jobs to finish...
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 101
seconds: 1
```
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling libc v0.2.191
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
error[E0433]: cannot find module or crate `backend` in this scope
  --> sandbox/src/lib.rs:48:18
   |
48 |     let (a, b) = backend::stream_pair();
   |                  ^^^^^^^ use of unresolved module or unlinked crate `backend`
   |
   = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:109:19
    |
109 |         Sandboxed(backend::spawn(spec))
    |                   ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:137:18
    |
137 |     let stream = backend::lockdown(role, read);
    |                  ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:154:9
    |
154 |         backend::seal(self.role);
    |         ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:163:9
    |
163 |         backend::attempt_exec();
    |         ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:171:5
    |
171 |     backend::enter_reaper_if_requested();
    |     ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
  --> sandbox/src/lib.rs:41:20
   |
41 | pub struct Channel(backend::Stream);
   |                    ^^^^^^^ use of unresolved module or unlinked crate `backend`
   |
   = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
  --> sandbox/src/lib.rs:44:21
   |
44 | pub struct ChildEnd(backend::Stream);
   |                     ^^^^^^^ use of unresolved module or unlinked crate `backend`
   |
   = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `backend` in this scope
   --> sandbox/src/lib.rs:103:22
    |
103 | pub struct Sandboxed(backend::Process);
    |                      ^^^^^^^ use of unresolved module or unlinked crate `backend`
    |
    = help: if you wanted to use a crate named `backend`, use `cargo add backend` to add it to your `Cargo.toml`

For more information about this error, try `rustc --explain E0433`.
error: could not compile `apiclient-sandbox` (lib) due to 9 previous errors
```

red steps: 3
