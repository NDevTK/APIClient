# Darwin host build
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: a0cace9d54b2cfb0ab8d0a2828887755066e262c
run: https://github.com/NDevTK/APIClient/actions/runs/50680185931 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 1
```
info: syncing channel updates for 1.97.0-aarch64-apple-darwin
info: latest update on 2026-07-09 for version 1.97.0 (2d8144b78 2026-07-07)
info: downloading 2 components
rustc 1.97.0 (2d8144b78 2026-07-07)
binary: rustc
commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3
commit-date: 2026-07-07
host: aarch64-apple-darwin
release: 1.97.0
LLVM version: 22.1.6
```

## build
command: cargo build --locked --release -p apiclient-host -p apiclient-net-process
exit: 101
seconds: 235
```
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling core-foundation v0.9.4
   Compiling cc v1.12.0
   Compiling wasmtime-environ v51.0.0
   Compiling aes-gcm v0.11.1
   Compiling chacha20poly1305 v0.11.0
   Compiling block2 v0.5.1
   Compiling p256 v0.14.0
   Compiling p384 v0.14.0
   Compiling p521 v0.14.0
   Compiling foreign-types-macros v0.2.4
   Compiling foreign-types-shared v0.3.1
   Compiling base64 v0.22.1
   Compiling rustix v1.1.6
   Compiling mach2 v0.6.0
   Compiling zmij v1.0.23
   Compiling dispatch v0.2.0
   Compiling bitflags v1.3.2
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling cfg_aliases v0.2.2
   Compiling tracing-core v0.1.36
   Compiling pin-project-lite v0.2.18
   Compiling tracing v0.1.44
   Compiling winit v0.30.12
   Compiling core-graphics-types v0.1.3
   Compiling objc2-foundation v0.2.2
   Compiling cranelift-native v0.138.0
   Compiling foreign-types v0.5.0
   Compiling wasmtime v51.0.0
   Compiling itertools v0.14.0
   Compiling cranelift-frontend v0.138.0
   Compiling objc2-foundation v0.3.2
   Compiling errno v0.3.15
   Compiling ref-cast v1.0.27
   Compiling percent-encoding v2.3.2
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling raw-window-handle v0.6.2
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
   Compiling serde_json v1.0.154
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling form_urlencoded v1.2.3
   Compiling objc2-quartz-core v0.3.2
   Compiling rayon v1.12.0
   Compiling core-graphics v0.23.2
   Compiling objc2-app-kit v0.2.2
   Compiling objc2-core-graphics v0.3.2
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling ref-cast-impl v1.0.27
   Compiling async-trait v0.1.92
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
   Compiling once_cell v1.21.4
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling dpi v0.1.2
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling cursor-icon v1.2.0
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling smol_str v0.2.2
   Compiling itoa v1.0.19
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling softbuffer v0.4.8
   Compiling url v2.5.8
error[E0432]: unresolved import `apiclient_net_stack::socket::transport_client_socket_pool`
  --> net/src/protocol.rs:23:38
   |
23 | pub use apiclient_net_stack::socket::transport_client_socket_pool::{
   |                                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ could not find `transport_client_socket_pool` in `socket`
   |
note: found an item that was configured out
  --> net_stack/src/socket/mod.rs:23:9
   |
22 | #[cfg(any(target_os = "linux", windows))]
   |          ------------------------------ the item is gated here
23 | pub mod transport_client_socket_pool;
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

For more information about this error, try `rustc --explain E0432`.
error: could not compile `apiclient-net` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
432-   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
433-   Compiling softbuffer v0.4.8
434-   Compiling url v2.5.8
435:error[E0432]: unresolved import `apiclient_net_stack::socket::transport_client_socket_pool`
436-  --> net/src/protocol.rs:23:38
437-   |
438-23 | pub use apiclient_net_stack::socket::transport_client_socket_pool::{
439-   |                                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ could not find `transport_client_socket_pool` in `socket`
440-   |
441-note: found an item that was configured out
442-  --> net_stack/src/socket/mod.rs:23:9
443-   |
444-22 | #[cfg(any(target_os = "linux", windows))]
445-   |          ------------------------------ the item is gated here
446-23 | pub mod transport_client_socket_pool;
447-   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
448-
449-For more information about this error, try `rustc --explain E0432`.
450:error: could not compile `apiclient-net` (lib) due to 1 previous error
451-warning: build failed, waiting for other jobs to finish...
```

## no probe feature
command: bash -c t="$(cargo tree --locked -e features -p apiclient-host -p apiclient-net-process \
  -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"
exit: 0
seconds: 1
```
```

## copy
command: cp target/release/apiclient-host target/release/apiclient-net-process /Users/runner/work/_temp/built/
exit: 1
seconds: 0
```
cp: target/release/apiclient-host: No such file or directory
cp: target/release/apiclient-net-process: No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## apiclient-host --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-host apiclient-host 584288bba861aacfc3cd60df8a88407237cb70d9f123126253ddeb5461b33bd7
exit: 1
seconds: 0
```
-: /Users/runner/work/_temp/built/apiclient-host: No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-net-process apiclient-net-process 584288bba861aacfc3cd60df8a88407237cb70d9f123126253ddeb5461b33bd7
exit: 1
seconds: 0
```
-: /Users/runner/work/_temp/built/apiclient-net-process: No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## sandbox selftest
command: /Users/runner/work/_temp/built/apiclient-host --sandbox-selftest --net-process /Users/runner/work/_temp/built/apiclient-net-process
exit: 127
seconds: 0
```
../testing/ci/report.sh: line 24: /Users/runner/work/_temp/built/apiclient-host: No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 5
