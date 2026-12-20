# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: a0cace9d54b2cfb0ab8d0a2828887755066e262c
run: https://github.com/NDevTK/APIClient/actions/runs/50680185931 attempt 1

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
seconds: 2
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --all-targets -- -D warnings
exit: 101
seconds: 138
```
    Checking p384 v0.14.0
    Checking p256 v0.14.0
    Checking p521 v0.14.0
   Compiling foreign-types-macros v0.2.4
    Checking base64 v0.22.1
    Checking arbitrary v1.5.0
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling find-msvc-tools v0.1.16
   Compiling shlex v2.0.1
   Compiling rustix v1.1.6
    Checking rustc-hash v2.1.3
    Checking regalloc2 v0.15.3
    Checking cranelift-control v0.138.0
   Compiling cc v1.12.0
    Checking semver v1.0.28
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
    Checking wasmparser v0.263.0
   Compiling wasmtime v51.0.0
   Compiling cfg_aliases v0.2.2
    Checking leb128fmt v0.1.0
    Checking termcolor v1.4.1
    Checking wasmprinter v0.263.0
    Checking wasm-encoder v0.263.0
   Compiling winit v0.30.12
    Checking object v0.40.0
   Compiling async-trait v0.1.92
    Checking either v1.19.0
    Checking wasmtime-internal-component-util v51.0.0
    Checking wasmtime-environ v51.0.0
    Checking objc2-core-foundation v0.3.2
    Checking objc2 v0.5.3
    Checking core-foundation-sys v0.8.7
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
    Checking mach2 v0.6.0
    Checking itoa v1.0.19
   Compiling ref-cast v1.0.27
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
    Checking core-foundation v0.9.4
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Checking block2 v0.5.1
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
    Checking errno v0.3.15
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
    Checking tracing-core v0.1.36
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
    Checking bitflags v1.3.2
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
    Checking dispatch v0.2.0
    Checking pin-project-lite v0.2.18
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
    Checking foreign-types-shared v0.3.1
    Checking foreign-types v0.5.0
    Checking tracing v0.1.44
    Checking objc2-foundation v0.2.2
    Checking core-graphics-types v0.1.3
    Checking rayon v1.12.0
    Checking objc2-foundation v0.3.2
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

    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking percent-encoding v2.3.2
For more information about this error, try `rustc --explain E0432`.
error: could not compile `apiclient-net` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
418-    Checking core-graphics-types v0.1.3
419-    Checking rayon v1.12.0
420-    Checking objc2-foundation v0.3.2
421:error[E0432]: unresolved import `apiclient_net_stack::socket::transport_client_socket_pool`
422-  --> net/src/protocol.rs:23:38
423-   |
424-23 | pub use apiclient_net_stack::socket::transport_client_socket_pool::{
425-   |                                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ could not find `transport_client_socket_pool` in `socket`
426-   |
427-note: found an item that was configured out
428-  --> net_stack/src/socket/mod.rs:23:9
429-   |
430-22 | #[cfg(any(target_os = "linux", windows))]
431-   |          ------------------------------ the item is gated here
432-23 | pub mod transport_client_socket_pool;
433-   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
434-
435-    Checking wasmtime-internal-jit-icache-coherence v51.0.0
436-    Checking percent-encoding v2.3.2
437-For more information about this error, try `rustc --explain E0432`.
438:error: could not compile `apiclient-net` (lib) due to 1 previous error
439-warning: build failed, waiting for other jobs to finish...
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 2
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.18s
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 334
```
   Compiling digest v0.10.7
   Compiling cpufeatures v0.2.17
   Compiling equivalent v1.0.3
   Compiling indexmap v2.14.2
   Compiling sha2 v0.10.9
   Compiling cranelift-bitset v0.138.0
   Compiling objc2-encode v4.1.0
   Compiling thiserror v2.0.21
   Compiling log v0.4.35
   Compiling cobs v0.3.0
   Compiling cranelift-entity v0.138.0
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling hashbrown v0.16.1
   Compiling allocator-api2 v0.2.22
   Compiling fnv v1.0.7
   Compiling gimli v0.33.0
   Compiling bumpalo v3.20.4
   Compiling cranelift-bforest v0.138.0
   Compiling postcard v1.2.0
   Compiling zmij v1.0.23
   Compiling target-lexicon v0.13.6
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling itoa v1.0.19
   Compiling rustc-hash v2.1.3
   Compiling arbitrary v1.5.0
   Compiling regalloc2 v0.15.3
   Compiling cranelift-control v0.138.0
   Compiling serde_json v1.0.154
   Compiling pulley-interpreter v51.0.0
   Compiling cranelift-assembler-x64 v0.138.0
   Compiling semver v1.0.28
   Compiling cranelift-codegen-shared v0.138.0
   Compiling cranelift-codegen v0.138.0
   Compiling wasmparser v0.263.0
   Compiling anyhow v1.0.105
   Compiling crossbeam-utils v0.8.23
   Compiling crc32fast v1.5.6
   Compiling termcolor v1.4.1
   Compiling leb128fmt v0.1.0
   Compiling wasm-encoder v0.263.0
   Compiling wasmprinter v0.263.0
   Compiling object v0.40.0
   Compiling crossbeam-epoch v0.9.21
   Compiling objc2 v0.6.5
   Compiling objc-sys v0.3.5
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling either v1.19.0
   Compiling wasmtime-environ v51.0.0
   Compiling objc2-core-foundation v0.3.2
   Compiling objc2 v0.5.3
   Compiling crossbeam-deque v0.8.8
   Compiling mach2 v0.6.0
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling core-foundation-sys v0.8.7
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling core-foundation v0.9.4
   Compiling cranelift-native v0.138.0
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling rayon-core v1.13.0
   Compiling block2 v0.5.1
   Compiling itertools v0.14.0
   Compiling cranelift-frontend v0.138.0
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
146-   Compiling block2 v0.5.1
147-   Compiling itertools v0.14.0
148-   Compiling cranelift-frontend v0.138.0
149:error[E0432]: unresolved import `apiclient_net_stack::socket::transport_client_socket_pool`
150-  --> net/src/protocol.rs:23:38
151-   |
152-23 | pub use apiclient_net_stack::socket::transport_client_socket_pool::{
153-   |                                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ could not find `transport_client_socket_pool` in `socket`
154-   |
155-note: found an item that was configured out
156-  --> net_stack/src/socket/mod.rs:23:9
157-   |
158-22 | #[cfg(any(target_os = "linux", windows))]
159-   |          ------------------------------ the item is gated here
160-23 | pub mod transport_client_socket_pool;
161-   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
162-
163-For more information about this error, try `rustc --explain E0432`.
164:error: could not compile `apiclient-net` (lib) due to 1 previous error
165-warning: build failed, waiting for other jobs to finish...
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 10
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3.85s
     Running `target/host-dev/examples/sandbox_probe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=1", Some(Ended(Code(0))), "ok")	"ok"	holds
engine role sealed: exec	Code(126)	Code(0)	holds
network role sealed: exec	Code(126)	Code(0)	holds
Seatbelt: the engine role reads no file	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: the network role reads the file its spawn grants and no other	("granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: TCP connect, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: UDP send, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: bind, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: a signal to another process, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: fork, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
a sandbox ends with its spawner	"spawner ended at once: ended; after its lockdown: ended"	"alive=true,true"	holds
the program's signal and its exit	Terminated(6)	(Code(0), Code(0))	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
```
ran:
```
     Running `target/host-dev/examples/sandbox_probe`
```

## wire
command: bash -c chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
  && node ../testing/wire_native.mjs --chrome "$chrome" - /Users/runner/work/_temp/cft
exit: 1
seconds: 74
```
   Compiling cfg-if v1.0.5
   Compiling base16ct v1.0.0
   Compiling tinystr v0.8.5
   Compiling sec1 v0.8.1
   Compiling hkdf v0.13.0
   Compiling utf_types v1.0.0
   Compiling litemap v0.8.3
   Compiling writeable v0.6.4
   Compiling utf8_iter v1.1.0
   Compiling elliptic-curve v0.14.3
   Compiling potential_utf v0.1.6
   Compiling icu_locale_core v2.4.0
   Compiling primefield v0.14.0
   Compiling cipher v0.5.2
   Compiling zerotrie v0.2.5
   Compiling universal-hash v0.6.1
   Compiling icu_properties_data v2.3.0
   Compiling icu_normalizer_data v2.3.0
   Compiling wnaf v0.14.1
   Compiling icu_provider v2.4.0
   Compiling icu_collections v2.3.0
   Compiling rfc6979 v0.6.0
   Compiling signature v3.0.0
   Compiling ecdsa v0.17.0
   Compiling primeorder v0.14.0
   Compiling sha2 v0.11.3
   Compiling smallvec v1.16.6
   Compiling icu_normalizer v2.3.0
   Compiling icu_properties v2.3.0
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling getrandom v0.4.3
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling public_suffix v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling ghash v0.6.0
   Compiling poly1305 v0.9.1
   Compiling idna_adapter v1.2.2
   Compiling ctr v0.10.1
   Compiling chacha20 v0.10.2
   Compiling aes v0.9.4
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-net-stack v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_stack)
   Compiling chacha20poly1305 v0.11.0
   Compiling aes-gcm v0.11.1
   Compiling idna v1.1.0
   Compiling p384 v0.14.0
   Compiling p256 v0.14.0
   Compiling p521 v0.14.0
   Compiling base64 v0.22.1
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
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
file:///Users/runner/work/APIClient/APIClient/engine/native_host.mjs:187
    throw new Error("[native-host] cargo did not build and install the binary " + name);
          ^

Error: [native-host] cargo did not build and install the binary apiclient-net-process
    at hostBin (file:///Users/runner/work/APIClient/APIClient/engine/native_host.mjs:187:11)
    at file:///Users/runner/work/APIClient/APIClient/testing/wire_native.mjs:28:20
    at ModuleJob.run (node:internal/modules/esm/module_job:561:25)
    at async node:internal/modules/esm/loader:647:26
    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:101:5)

Node.js v24.24.0
```
reasons:
```
85-   Compiling base64 v0.22.1
86-   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
87-   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
88:error[E0432]: unresolved import `apiclient_net_stack::socket::transport_client_socket_pool`
89-  --> net/src/protocol.rs:23:38
90-   |
91-23 | pub use apiclient_net_stack::socket::transport_client_socket_pool::{
92-   |                                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ could not find `transport_client_socket_pool` in `socket`
93-   |
94-note: found an item that was configured out
95-  --> net_stack/src/socket/mod.rs:23:9
96-   |
97-22 | #[cfg(any(target_os = "linux", windows))]
98-   |          ------------------------------ the item is gated here
99-23 | pub mod transport_client_socket_pool;
100-   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
101-
102-For more information about this error, try `rustc --explain E0432`.
103:error: could not compile `apiclient-net` (lib) due to 1 previous error
104-warning: build failed, waiting for other jobs to finish...
105-file:///Users/runner/work/APIClient/APIClient/engine/native_host.mjs:187
106-    throw new Error("[native-host] cargo did not build and install the binary " + name);
107-          ^
108-
109-Error: [native-host] cargo did not build and install the binary apiclient-net-process
110-    at hostBin (file:///Users/runner/work/APIClient/APIClient/engine/native_host.mjs:187:11)
111-    at file:///Users/runner/work/APIClient/APIClient/testing/wire_native.mjs:28:20
112-    at ModuleJob.run (node:internal/modules/esm/module_job:561:25)
113-    at async node:internal/modules/esm/loader:647:26
114-    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:101:5)
115-
116-Node.js v24.24.0
```

red steps: 3
