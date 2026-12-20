# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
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
seconds: 126
```
   Compiling winit v0.30.12
    Checking wasm-encoder v0.263.0
    Checking wasmprinter v0.263.0
    Checking object v0.40.0
   Compiling async-trait v0.1.92
    Checking wasmtime-internal-component-util v51.0.0
    Checking either v1.19.0
    Checking wasmtime-environ v51.0.0
    Checking objc2 v0.5.3
    Checking objc2-core-foundation v0.3.2
    Checking itoa v1.0.19
   Compiling ref-cast v1.0.27
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
    Checking mach2 v0.6.0
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
    Checking core-foundation-sys v0.8.7
    Checking core-foundation v0.9.4
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Checking block2 v0.5.1
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
    Checking errno v0.3.15
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
    Checking pin-project-lite v0.2.18
    Checking foreign-types-shared v0.3.1
    Checking bitflags v1.3.2
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
    Checking dispatch v0.2.0
    Checking tracing-core v0.1.36
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
    Checking tracing v0.1.44
    Checking objc2-foundation v0.2.2
    Checking core-graphics-types v0.1.3
    Checking foreign-types v0.5.0
    Checking rayon v1.12.0
    Checking objc2-foundation v0.3.2
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking once_cell v1.21.4
    Checking raw-window-handle v0.6.2
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking objc2-quartz-core v0.3.2
    Checking objc2-app-kit v0.2.2
    Checking core-graphics v0.23.2
    Checking objc2-core-graphics v0.3.2
    Checking smol_str v0.2.2
    Checking dpi v0.1.2
    Checking cursor-icon v1.2.0
    Checking softbuffer v0.4.8
    Checking url v2.5.8
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
error: the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it
  --> net_process/src/main.rs:20:1
   |
20 | / compile_error!(
21 | |     "the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own \
22 | |      (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it"
23 | | );
   | |_^

error[E0432]: unresolved import `message_pump_epoll`
   --> net_process/src/main.rs:367:13
    |
367 |         use message_pump_epoll::{DelayedRunTime, NextWorkInfo};
    |             ^^^^^^^^^^^^^^^^^^ use of unresolved module or unlinked crate `message_pump_epoll`
    |
help: to make use of source file net_process/src/message_pump_epoll.rs, use `mod message_pump_epoll` in this file to declare the module
    |
 16 + mod message_pump_epoll;
    |

For more information about this error, try `rustc --explain E0432`.
error: could not compile `apiclient-net-process` (bin "apiclient-net-process" test) due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
436-   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
437-    Checking base64 v0.23.1
438-    Checking sfv v0.16.1
439:error: the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it
440-  --> net_process/src/main.rs:20:1
441-   |
442-20 | / compile_error!(
443-21 | |     "the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own \
444-22 | |      (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it"
445-23 | | );
446-   | |_^
447-
448:error[E0432]: unresolved import `message_pump_epoll`
449-   --> net_process/src/main.rs:367:13
450-    |
451-367 |         use message_pump_epoll::{DelayedRunTime, NextWorkInfo};
452-    |             ^^^^^^^^^^^^^^^^^^ use of unresolved module or unlinked crate `message_pump_epoll`
453-    |
454-help: to make use of source file net_process/src/message_pump_epoll.rs, use `mod message_pump_epoll` in this file to declare the module
455-    |
456- 16 + mod message_pump_epoll;
457-    |
458-
459-For more information about this error, try `rustc --explain E0432`.
460:error: could not compile `apiclient-net-process` (bin "apiclient-net-process" test) due to 2 previous errors
461-warning: build failed, waiting for other jobs to finish...
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 101
seconds: 1
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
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
1-   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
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

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 473
```
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling either v1.19.0
   Compiling wasmtime-environ v51.0.0
   Compiling objc2 v0.5.3
   Compiling objc2-core-foundation v0.3.2
   Compiling crossbeam-deque v0.8.8
   Compiling mach2 v0.6.0
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling core-foundation-sys v0.8.7
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling core-foundation v0.9.4
   Compiling cranelift-native v0.138.0
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling rayon-core v1.13.0
   Compiling block2 v0.5.1
   Compiling itertools v0.14.0
   Compiling cranelift-frontend v0.138.0
   Compiling errno v0.3.15
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling bitflags v1.3.2
   Compiling foreign-types-shared v0.3.1
   Compiling dispatch v0.2.0
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling tracing-core v0.1.36
   Compiling percent-encoding v2.3.2
   Compiling pin-project-lite v0.2.18
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling tracing v0.1.44
   Compiling form_urlencoded v1.2.3
   Compiling objc2-foundation v0.2.2
   Compiling foreign-types v0.5.0
   Compiling core-graphics-types v0.1.3
   Compiling rustix v1.1.6
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling rayon v1.12.0
   Compiling objc2-foundation v0.3.2
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling once_cell v1.21.4
   Compiling raw-window-handle v0.6.2
   Compiling wasmtime v51.0.0
   Compiling objc2-quartz-core v0.3.2
   Compiling core-graphics v0.23.2
   Compiling objc2-app-kit v0.2.2
   Compiling url v2.5.8
   Compiling objc2-core-graphics v0.3.2
   Compiling dpi v0.1.2
   Compiling smol_str v0.2.2
   Compiling cursor-icon v1.2.0
   Compiling winit v0.30.12
   Compiling softbuffer v0.4.8
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
   Compiling ref-cast v1.0.27
   Compiling base64 v0.23.1
   Compiling sfv v0.16.1
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
error: the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it
  --> net_process/src/main.rs:20:1
   |
20 | / compile_error!(
21 | |     "the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own \
22 | |      (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it"
23 | | );
   | |_^

error[E0432]: unresolved import `message_pump_epoll`
   --> net_process/src/main.rs:367:13
    |
367 |         use message_pump_epoll::{DelayedRunTime, NextWorkInfo};
    |             ^^^^^^^^^^^^^^^^^^ use of unresolved module or unlinked crate `message_pump_epoll`
    |
help: to make use of source file net_process/src/message_pump_epoll.rs, use `mod message_pump_epoll` in this file to declare the module
    |
 16 + mod message_pump_epoll;
    |

For more information about this error, try `rustc --explain E0432`.
error: could not compile `apiclient-net-process` (bin "apiclient-net-process" test) due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
186-   Compiling base64 v0.23.1
187-   Compiling sfv v0.16.1
188-   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
189:error: the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it
190-  --> net_process/src/main.rs:20:1
191-   |
192-20 | / compile_error!(
193-21 | |     "the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own \
194-22 | |      (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it"
195-23 | | );
196-   | |_^
197-
198:error[E0432]: unresolved import `message_pump_epoll`
199-   --> net_process/src/main.rs:367:13
200-    |
201-367 |         use message_pump_epoll::{DelayedRunTime, NextWorkInfo};
202-    |             ^^^^^^^^^^^^^^^^^^ use of unresolved module or unlinked crate `message_pump_epoll`
203-    |
204-help: to make use of source file net_process/src/message_pump_epoll.rs, use `mod message_pump_epoll` in this file to declare the module
205-    |
206- 16 + mod message_pump_epoll;
207-    |
208-
209-For more information about this error, try `rustc --explain E0432`.
210:error: could not compile `apiclient-net-process` (bin "apiclient-net-process" test) due to 2 previous errors
211-warning: build failed, waiting for other jobs to finish...
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 101
seconds: 1
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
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
1-   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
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
  && node ../testing/wire_native.mjs --chrome "$chrome" - /Users/runner/work/_temp/cft
exit: 1
seconds: 61
```
   Compiling writeable v0.6.4
   Compiling utf_types v1.0.0
   Compiling litemap v0.8.3
   Compiling utf8_iter v1.1.0
   Compiling elliptic-curve v0.14.3
   Compiling icu_locale_core v2.4.0
   Compiling potential_utf v0.1.6
   Compiling zerotrie v0.2.5
   Compiling primefield v0.14.0
   Compiling cipher v0.5.2
   Compiling universal-hash v0.6.1
   Compiling icu_properties_data v2.3.0
   Compiling icu_normalizer_data v2.3.0
   Compiling wnaf v0.14.1
   Compiling icu_collections v2.3.0
   Compiling icu_provider v2.4.0
   Compiling rfc6979 v0.6.0
   Compiling signature v3.0.0
   Compiling primeorder v0.14.0
   Compiling ecdsa v0.17.0
   Compiling sha2 v0.11.3
   Compiling smallvec v1.16.6
   Compiling icu_normalizer v2.3.0
   Compiling icu_properties v2.3.0
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling public_suffix v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling getrandom v0.4.3
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling ghash v0.6.0
   Compiling idna_adapter v1.2.2
   Compiling chacha20 v0.10.2
   Compiling aes v0.9.4
   Compiling ctr v0.10.1
   Compiling poly1305 v0.9.1
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-net-stack v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_stack)
   Compiling chacha20poly1305 v0.11.0
   Compiling aes-gcm v0.11.1
   Compiling idna v1.1.0
   Compiling p521 v0.14.0
   Compiling p256 v0.14.0
   Compiling p384 v0.14.0
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling base64 v0.22.1
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
error: the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it
  --> net_process/src/main.rs:20:1
   |
20 | / compile_error!(
21 | |     "the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own \
22 | |      (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it"
23 | | );
   | |_^

error[E0432]: unresolved import `message_pump_epoll`
   --> net_process/src/main.rs:367:13
    |
367 |         use message_pump_epoll::{DelayedRunTime, NextWorkInfo};
    |             ^^^^^^^^^^^^^^^^^^ use of unresolved module or unlinked crate `message_pump_epoll`
    |
help: to make use of source file net_process/src/message_pump_epoll.rs, use `mod message_pump_epoll` in this file to declare the module
    |
 16 + mod message_pump_epoll;
    |

For more information about this error, try `rustc --explain E0432`.
error: could not compile `apiclient-net-process` (bin "apiclient-net-process") due to 2 previous errors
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
85-   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
86-   Compiling base64 v0.22.1
87-   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
88:error: the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it
89-  --> net_process/src/main.rs:20:1
90-   |
91-20 | / compile_error!(
92-21 | |     "the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own \
93-22 | |      (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it"
94-23 | | );
95-   | |_^
96-
97:error[E0432]: unresolved import `message_pump_epoll`
98-   --> net_process/src/main.rs:367:13
99-    |
100-367 |         use message_pump_epoll::{DelayedRunTime, NextWorkInfo};
101-    |             ^^^^^^^^^^^^^^^^^^ use of unresolved module or unlinked crate `message_pump_epoll`
102-    |
103-help: to make use of source file net_process/src/message_pump_epoll.rs, use `mod message_pump_epoll` in this file to declare the module
104-    |
105- 16 + mod message_pump_epoll;
106-    |
107-
108-For more information about this error, try `rustc --explain E0432`.
109:error: could not compile `apiclient-net-process` (bin "apiclient-net-process") due to 2 previous errors
110-file:///Users/runner/work/APIClient/APIClient/engine/native_host.mjs:187
111-    throw new Error("[native-host] cargo did not build and install the binary " + name);
112-          ^
113-
114-Error: [native-host] cargo did not build and install the binary apiclient-net-process
115-    at hostBin (file:///Users/runner/work/APIClient/APIClient/engine/native_host.mjs:187:11)
116-    at file:///Users/runner/work/APIClient/APIClient/testing/wire_native.mjs:28:20
117-    at ModuleJob.run (node:internal/modules/esm/module_job:561:25)
118-    at async node:internal/modules/esm/loader:647:26
119-    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:101:5)
120-
121-Node.js v24.24.0
```

red steps: 5
