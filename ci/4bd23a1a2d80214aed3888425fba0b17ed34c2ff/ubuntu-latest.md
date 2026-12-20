# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 4bd23a1a2d80214aed3888425fba0b17ed34c2ff
run: https://github.com/NDevTK/APIClient/actions/runs/50641393851 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 0
```
rustc 1.97.0 (2d8144b78 2026-07-07)
binary: rustc
commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3
commit-date: 2026-07-07
host: x86_64-unknown-linux-gnu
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
exit: 0
seconds: 126
```
    Checking aes-gcm v0.11.1
    Checking cranelift-control v0.138.0
    Checking p256 v0.14.0
    Checking p384 v0.14.0
    Checking p521 v0.14.0
   Compiling x11-dl v2.21.0
   Compiling tiny-xlib v0.2.5
   Compiling ahash v0.8.15
    Checking semver v1.0.28
   Compiling smithay-client-toolkit v0.19.2
    Checking base64 v0.22.1
   Compiling apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
   Compiling apiclient-view v0.0.0 (/home/runner/work/APIClient/APIClient/host/view)
   Compiling mime_sniff v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/mime_sniff)
    Checking wasmparser v0.263.0
   Compiling wasmtime v51.0.0
   Compiling cfg_aliases v0.2.2
    Checking termcolor v1.4.1
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
    Checking wasmprinter v0.263.0
   Compiling winit v0.30.12
    Checking object v0.40.0
   Compiling async-trait v0.1.92
    Checking either v1.19.0
    Checking percent-encoding v2.3.2
    Checking wasmtime-internal-component-util v51.0.0
    Checking linux-raw-sys v0.4.15
    Checking wasmtime-environ v51.0.0
    Checking wayland-protocols v0.32.13
    Checking polling v3.11.0
   Compiling ref-cast v1.0.27
   Compiling apiclient-engine v0.0.0 (/home/runner/work/APIClient/APIClient/host/engine)
    Checking as-raw-xcb-connection v1.0.1
    Checking itoa v1.0.19
    Checking pin-project-lite v0.2.18
   Compiling apiclient-zone v0.0.0 (/home/runner/work/APIClient/APIClient/host/zone)
    Checking tracing-core v0.1.36
    Checking slab v0.4.12
    Checking calloop v0.13.0
    Checking tracing v0.1.44
    Checking itertools v0.14.0
    Checking gethostname v1.1.0
    Checking memmap2 v0.9.12
   Compiling ref-cast-impl v1.0.27
    Checking x11rb-protocol v0.13.2
   Compiling cookie_jar v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/cookie_jar)
    Checking cursor-icon v1.2.0
   Compiling fetch_metadata v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling apiclient-compositor v0.0.0 (/home/runner/work/APIClient/APIClient/host/compositor)
    Checking xkeysym v0.2.1
   Compiling apiclient-window v0.0.0 (/home/runner/work/APIClient/APIClient/host/window)
    Checking xcursor v0.3.11
   Compiling http_cache v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/http_cache)
    Checking wayland-cursor v0.31.14
    Checking wayland-csd-frame v0.3.0
    Checking x11rb v0.13.2
    Checking rayon v1.12.0
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Checking calloop-wayland-source v0.3.0
    Checking wayland-protocols-wlr v0.3.12
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking memfd v0.6.6
    Checking raw-window-handle v0.6.2
    Checking ctor v0.10.1
    Checking bytemuck v1.25.2
    Checking xkbcommon-dl v0.4.2
    Checking wayland-protocols-plasma v0.3.12
    Checking form_urlencoded v1.2.3
    Checking smol_str v0.2.2
    Checking dpi v0.1.2
    Checking fastrand v2.5.0
    Checking softbuffer v0.4.8
    Checking url v2.5.8
   Compiling apiclient-host v0.0.0 (/home/runner/work/APIClient/APIClient/host)
    Checking base64 v0.23.1
   Compiling apiclient-net-process v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_process)
    Checking sfv v0.16.1
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2m 06s
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 101
seconds: 1
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
error[E0425]: cannot find function `raise_stop` in module `apiclient_sandbox::platform`
   --> sandbox/../../testing/native/sandbox_probe.rs:165:50
    |
165 |                     apiclient_sandbox::platform::raise_stop();
    |                                                  ^^^^^^^^^^ not found in `apiclient_sandbox::platform`

error[E0308]: mismatched types
   --> sandbox/../../testing/native/sandbox_probe.rs:294:31
    |
294 |         let mut s = stream_of(inbox.take(&frame[2..]));
    |                     --------- ^^^^^^^^^^^^^^^^^^^^^^^ expected `i32`, found `TcpStream`
    |                     |
    |                     arguments to this function are incorrect
    |
note: function defined here
   --> sandbox/../../testing/native/sandbox_probe.rs:250:8
    |
250 |     fn stream_of(raw: apiclient_sandbox::socket::RawSocket) -> std::net::TcpStream {
    |        ^^^^^^^^^ -----------------------------------------

Some errors have detailed explanations: E0308, E0425.
For more information about an error, try `rustc --explain E0308`.
error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 2 previous errors
```
reasons:
```
1-   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
2:error[E0425]: cannot find function `raise_stop` in module `apiclient_sandbox::platform`
3-   --> sandbox/../../testing/native/sandbox_probe.rs:165:50
4-    |
5-165 |                     apiclient_sandbox::platform::raise_stop();
6-    |                                                  ^^^^^^^^^^ not found in `apiclient_sandbox::platform`
7-
8:error[E0308]: mismatched types
9-   --> sandbox/../../testing/native/sandbox_probe.rs:294:31
10-    |
11-294 |         let mut s = stream_of(inbox.take(&frame[2..]));
12-    |                     --------- ^^^^^^^^^^^^^^^^^^^^^^^ expected `i32`, found `TcpStream`
13-    |                     |
14-    |                     arguments to this function are incorrect
15-    |
16-note: function defined here
17-   --> sandbox/../../testing/native/sandbox_probe.rs:250:8
18-    |
19-250 |     fn stream_of(raw: apiclient_sandbox::socket::RawSocket) -> std::net::TcpStream {
20-    |        ^^^^^^^^^ -----------------------------------------
21-
22-Some errors have detailed explanations: E0308, E0425.
23-For more information about an error, try `rustc --explain E0308`.
24:error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 2 previous errors
```

## apparmor profile
command: sudo bash sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/host/target/host-dev/** /home/runner/work/APIClient/APIClient/engine/host/out/native-drivers/*
exit: 0
seconds: 0
```
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 0
seconds: 475
```

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_net

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_net_stack

running 1 test
test net_stack/src/quiche/http2/decoder/decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBufferSubset (line 148) ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 2 tests
test net_stack/src/quiche/http2/decoder/decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBuffer<'a>::advance_cursor (line 61) - compile fail ... ok
test net_stack/src/quiche/http2/decoder/decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBufferSubset<'a,'b>::new (line 167) - compile fail ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

all doctests ran in 0.20s; merged doctests compilation took 0.17s
   Doc-tests apiclient_sandbox

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_view

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_window

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_zone

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests cookie_jar

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests fetch_metadata

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests http_cache

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests mime_sniff

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests public_suffix

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_check-e725440324991979)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_compositor-dbbd13c7edecf1a2)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_engine-4762d958e27e7d62)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-1cd8e9a944aa7f67)
engine_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_host-3be4622e3f69126e)
test result: ok. 98 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running tests/engine_role.rs (target/host-dev/deps/engine_role-ff5d34921b524051)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net-139f4ddcee13e035)
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/net_process_ends.rs (target/host-dev/deps/net_process_ends-ef406576b99e0b3d)
net_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_net_process-4b56dbb2eab58d9a)
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net_stack-4789248e46392829)
test result: ok. 3067 passed; 0 failed; 26 ignored; 0 measured; 0 filtered out; finished in 1.06s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_sandbox-6473c6dd9b1f81d7)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_view-9628deacce6b9e36)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_window-1bc713030bd81cba)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_zone-2f11c0a6a5b1c940)
test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
     Running unittests src/lib.rs (target/host-dev/deps/cookie_jar-2f1958f872e76129)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/fetch_metadata-115915bcdff6b8e5)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/http_cache-91b0d1c2092a25d9)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/mime_sniff-75f73f229b563525)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/public_suffix-c251efdd9ac0a5e9)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 101
seconds: 1
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
error[E0425]: cannot find function `raise_stop` in module `apiclient_sandbox::platform`
   --> sandbox/../../testing/native/sandbox_probe.rs:165:50
    |
165 |                     apiclient_sandbox::platform::raise_stop();
    |                                                  ^^^^^^^^^^ not found in `apiclient_sandbox::platform`

error[E0308]: mismatched types
   --> sandbox/../../testing/native/sandbox_probe.rs:294:31
    |
294 |         let mut s = stream_of(inbox.take(&frame[2..]));
    |                     --------- ^^^^^^^^^^^^^^^^^^^^^^^ expected `i32`, found `TcpStream`
    |                     |
    |                     arguments to this function are incorrect
    |
note: function defined here
   --> sandbox/../../testing/native/sandbox_probe.rs:250:8
    |
250 |     fn stream_of(raw: apiclient_sandbox::socket::RawSocket) -> std::net::TcpStream {
    |        ^^^^^^^^^ -----------------------------------------

Some errors have detailed explanations: E0308, E0425.
For more information about an error, try `rustc --explain E0308`.
error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 2 previous errors
```
reasons:
```
1-   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
2:error[E0425]: cannot find function `raise_stop` in module `apiclient_sandbox::platform`
3-   --> sandbox/../../testing/native/sandbox_probe.rs:165:50
4-    |
5-165 |                     apiclient_sandbox::platform::raise_stop();
6-    |                                                  ^^^^^^^^^^ not found in `apiclient_sandbox::platform`
7-
8:error[E0308]: mismatched types
9-   --> sandbox/../../testing/native/sandbox_probe.rs:294:31
10-    |
11-294 |         let mut s = stream_of(inbox.take(&frame[2..]));
12-    |                     --------- ^^^^^^^^^^^^^^^^^^^^^^^ expected `i32`, found `TcpStream`
13-    |                     |
14-    |                     arguments to this function are incorrect
15-    |
16-note: function defined here
17-   --> sandbox/../../testing/native/sandbox_probe.rs:250:8
18-    |
19-250 |     fn stream_of(raw: apiclient_sandbox::socket::RawSocket) -> std::net::TcpStream {
20-    |        ^^^^^^^^^ -----------------------------------------
21-
22-Some errors have detailed explanations: E0308, E0425.
23-For more information about an error, try `rustc --explain E0308`.
24:error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 2 previous errors
```

## wire
command: bash -c chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
  && node ../testing/wire_native.mjs --chrome "$chrome" - /home/runner/work/_temp/cft
exit: 0
seconds: 55
```
   Compiling syn v3.0.10
   Compiling hybrid-array v0.4.15
   Compiling der v0.8.3
   Compiling crypto-common v0.2.2
   Compiling block-buffer v0.12.1
   Compiling crypto-bigint v0.7.11
   Compiling synstructure v0.14.0
   Compiling digest v0.11.3
   Compiling hmac v0.13.0
   Compiling inout v0.2.6
   Compiling cfg-if v1.0.5
   Compiling base16ct v1.0.0
   Compiling hkdf v0.13.0
   Compiling sec1 v0.8.1
   Compiling litemap v0.8.3
   Compiling utf_types v1.0.0
   Compiling writeable v0.6.4
   Compiling zerofrom-derive v0.1.8
   Compiling yoke-derive v0.8.4
   Compiling zerovec-derive v0.11.7
   Compiling zerofrom v0.1.8
   Compiling displaydoc v0.2.7
   Compiling yoke v0.8.4
   Compiling primefield v0.14.0
   Compiling elliptic-curve v0.14.3
   Compiling zerovec v0.11.9
   Compiling zerotrie v0.2.5
   Compiling utf8_iter v1.1.0
   Compiling cipher v0.5.2
   Compiling universal-hash v0.6.1
   Compiling icu_properties_data v2.3.0
   Compiling tinystr v0.8.5
   Compiling potential_utf v0.1.6
   Compiling icu_normalizer_data v2.3.0
   Compiling icu_locale_core v2.4.0
   Compiling icu_collections v2.3.0
   Compiling wnaf v0.14.1
   Compiling rfc6979 v0.6.0
   Compiling signature v3.0.0
   Compiling libc v0.2.191
   Compiling ecdsa v0.17.0
   Compiling primeorder v0.14.0
   Compiling sha2 v0.11.3
   Compiling smallvec v1.16.6
   Compiling icu_provider v2.4.0
   Compiling icu_properties v2.3.0
   Compiling icu_normalizer v2.3.0
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling getrandom v0.4.3
   Compiling public_suffix v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling idna_adapter v1.2.2
   Compiling ghash v0.6.0
   Compiling ctr v0.10.1
   Compiling chacha20 v0.10.2
   Compiling aes v0.9.4
   Compiling poly1305 v0.9.1
   Compiling apiclient-net-stack v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_stack)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling idna v1.1.0
   Compiling chacha20poly1305 v0.11.0
   Compiling aes-gcm v0.11.1
   Compiling p521 v0.14.0
   Compiling p256 v0.14.0
   Compiling p384 v0.14.0
   Compiling apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
   Compiling base64 v0.22.1
   Compiling apiclient-net-process v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_process)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 40.20s
[native-host] cargo build --locked --profile host-dev -p apiclient-net --example net_send_replay (target /home/runner/work/APIClient/APIClient/engine/.work/cargo-host-a90721a3b031e0e1c8bfc34ece79b660, locked with its copies)
   Compiling apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.37s
sandbox control	exec Terminated(31)	idle Code(0)
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
@PROCESS {"role":"network","zone_pid":18353,"pids":[18355,18356]}
reply	200	h2	2
reply	200	h2	2
connections: A 4 (3 without a request) B 1 (0 without a request); requests: A 2 B 2
0 differences: 0 caused by a managed Chrome policy, 0 not
```

red steps: 2
