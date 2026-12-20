# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 4bd23a1a2d80214aed3888425fba0b17ed34c2ff
run: https://github.com/NDevTK/APIClient/actions/runs/50641393851 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 1
```
rustc 1.97.0 (2d8144b78 2026-07-07)
binary: rustc
commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3
commit-date: 2026-07-07
host: x86_64-pc-windows-msvc
release: 1.97.0
LLVM version: 22.1.6
```

## fmt
command: cargo fmt --check
exit: 0
seconds: 4
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --all-targets -- -D warnings
exit: 101
seconds: 183
```
   Compiling cfg_aliases v0.2.2
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
   Compiling winit v0.30.12
    Checking wasmprinter v0.263.0
    Checking object v0.40.0
   Compiling async-trait v0.1.92
    Checking either v1.19.0
    Checking wasmtime-internal-component-util v51.0.0
    Checking wasmtime-environ v51.0.0
   Compiling ref-cast v1.0.27
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
    Checking itoa v1.0.19
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
    Checking pin-project-lite v0.2.18
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
    Checking tracing-core v0.1.36
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
    Checking tracing v0.1.44
    Checking windows-targets v0.52.6
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking raw-window-handle v0.6.2
    Checking once_cell v1.21.4
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking windows-sys v0.52.0
    Checking unicode-segmentation v1.13.3
    Checking dpi v0.1.2
    Checking smol_str v0.2.2
    Checking cursor-icon v1.2.0
    Checking url v2.5.8
    Checking softbuffer v0.4.8
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
    Checking base64 v0.23.1
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
    Checking sfv v0.16.1
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
error: the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it
  --> net_process\src\main.rs:20:1
   |
20 | / compile_error!(
21 | |     "the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own \
22 | |      (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it"
23 | | );
   | |_^

error[E0432]: unresolved import `std::os::fd`
  --> net_process\src\tcp_client_socket.rs:10:14
   |
10 | use std::os::fd::{AsRawFd, RawFd};
   |              ^^ could not find `fd` in `os`
   |
note: found an item that was configured out
  --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:187:9
  ::: /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:194:1
   |
   = note: the item is gated here

error[E0432]: unresolved import `message_pump_epoll`
   --> net_process\src\main.rs:367:13
    |
367 |         use message_pump_epoll::{DelayedRunTime, NextWorkInfo};
    |             ^^^^^^^^^^^^^^^^^^ use of unresolved module or unlinked crate `message_pump_epoll`
    |
help: to make use of source file net_process\src\message_pump_epoll.rs, use `mod message_pump_epoll` in this file to declare the module
    |
 16 + mod message_pump_epoll;
    |

For more information about this error, try `rustc --explain E0432`.
error: could not compile `apiclient-net-process` (bin "apiclient-net-process") due to 3 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `apiclient-net-process` (bin "apiclient-net-process" test) due to 3 previous errors
```
reasons:
```
398-    Checking sfv v0.16.1
399-    Checking cranelift-native v0.138.0
400-    Checking cranelift-frontend v0.138.0
401:error: the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it
402-  --> net_process\src\main.rs:20:1
403-   |
404-20 | / compile_error!(
405-21 | |     "the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own \
406-22 | |      (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it"
407-23 | | );
408-   | |_^
409-
410:error[E0432]: unresolved import `std::os::fd`
411-  --> net_process\src\tcp_client_socket.rs:10:14
412-   |
413-10 | use std::os::fd::{AsRawFd, RawFd};
414-   |              ^^ could not find `fd` in `os`
415-   |
416-note: found an item that was configured out
417-  --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:187:9
418-  ::: /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:194:1
419-   |
420-   = note: the item is gated here
421-
422:error[E0432]: unresolved import `message_pump_epoll`
423-   --> net_process\src\main.rs:367:13
424-    |
425-367 |         use message_pump_epoll::{DelayedRunTime, NextWorkInfo};
426-    |             ^^^^^^^^^^^^^^^^^^ use of unresolved module or unlinked crate `message_pump_epoll`
427-    |
428-help: to make use of source file net_process\src\message_pump_epoll.rs, use `mod message_pump_epoll` in this file to declare the module
429-    |
430- 16 + mod message_pump_epoll;
431-    |
432-
433-For more information about this error, try `rustc --explain E0432`.
434:error: could not compile `apiclient-net-process` (bin "apiclient-net-process") due to 3 previous errors
435-warning: build failed, waiting for other jobs to finish...
436:error: could not compile `apiclient-net-process` (bin "apiclient-net-process" test) due to 3 previous errors
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 101
seconds: 8
```
    Checking typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Checking windows-sys v0.61.2
    Checking generic-array v0.14.7
    Checking crypto-common v0.1.7
    Checking block-buffer v0.10.4
    Checking digest v0.10.7
    Checking sha2 v0.10.9
error[E0425]: cannot find function `raise_stop` in module `apiclient_sandbox::platform`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:165:50
    |
165 |                     apiclient_sandbox::platform::raise_stop();
    |                                                  ^^^^^^^^^^ not found in `apiclient_sandbox::platform`

error[E0308]: mismatched types
   --> sandbox\..\..\testing\native\sandbox_probe.rs:294:31
    |
294 |         let mut s = stream_of(inbox.take(&frame[2..]));
    |                     --------- ^^^^^^^^^^^^^^^^^^^^^^^ expected `u64`, found `TcpStream`
    |                     |
    |                     arguments to this function are incorrect
    |
note: function defined here
   --> sandbox\..\..\testing\native\sandbox_probe.rs:256:8
    |
256 |     fn stream_of(raw: apiclient_sandbox::socket::RawSocket) -> std::net::TcpStream {
    |        ^^^^^^^^^ -----------------------------------------

Some errors have detailed explanations: E0308, E0425.
For more information about an error, try `rustc --explain E0308`.
error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
6-    Checking block-buffer v0.10.4
7-    Checking digest v0.10.7
8-    Checking sha2 v0.10.9
9:error[E0425]: cannot find function `raise_stop` in module `apiclient_sandbox::platform`
10-   --> sandbox\..\..\testing\native\sandbox_probe.rs:165:50
11-    |
12-165 |                     apiclient_sandbox::platform::raise_stop();
13-    |                                                  ^^^^^^^^^^ not found in `apiclient_sandbox::platform`
14-
15:error[E0308]: mismatched types
16-   --> sandbox\..\..\testing\native\sandbox_probe.rs:294:31
17-    |
18-294 |         let mut s = stream_of(inbox.take(&frame[2..]));
19-    |                     --------- ^^^^^^^^^^^^^^^^^^^^^^^ expected `u64`, found `TcpStream`
20-    |                     |
21-    |                     arguments to this function are incorrect
22-    |
23-note: function defined here
24-   --> sandbox\..\..\testing\native\sandbox_probe.rs:256:8
25-    |
26-256 |     fn stream_of(raw: apiclient_sandbox::socket::RawSocket) -> std::net::TcpStream {
27-    |        ^^^^^^^^^ -----------------------------------------
28-
29-Some errors have detailed explanations: E0308, E0425.
30-For more information about an error, try `rustc --explain E0308`.
31:error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 2 previous errors
32-warning: build failed, waiting for other jobs to finish...
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 807
```
   Compiling object v0.40.0
   Compiling crossbeam-epoch v0.9.21
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling either v1.19.0
   Compiling wasmtime-environ v51.0.0
   Compiling crossbeam-deque v0.8.8
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling rayon-core v1.13.0
   Compiling itertools v0.14.0
   Compiling cranelift-native v0.138.0
   Compiling cranelift-frontend v0.138.0
   Compiling windows_x86_64_msvc v0.52.6
   Compiling pin-project-lite v0.2.18
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling tracing-core v0.1.36
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling percent-encoding v2.3.2
   Compiling form_urlencoded v1.2.3
   Compiling tracing v0.1.44
   Compiling windows-targets v0.52.6
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling rayon v1.12.0
   Compiling libc v0.2.191
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling once_cell v1.21.4
   Compiling raw-window-handle v0.6.2
   Compiling wasmtime v51.0.0
   Compiling windows-sys v0.52.0
   Compiling url v2.5.8
   Compiling smol_str v0.2.2
   Compiling dpi v0.1.2
   Compiling cursor-icon v1.2.0
   Compiling unicode-segmentation v1.13.3
   Compiling winit v0.30.12
   Compiling softbuffer v0.4.8
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
   Compiling ref-cast v1.0.27
   Compiling base64 v0.23.1
   Compiling sfv v0.16.1
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
error: the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it
  --> net_process\src\main.rs:20:1
   |
20 | / compile_error!(
21 | |     "the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own \
22 | |      (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it"
23 | | );
   | |_^

error[E0432]: unresolved import `std::os::fd`
  --> net_process\src\tcp_client_socket.rs:10:14
   |
10 | use std::os::fd::{AsRawFd, RawFd};
   |              ^^ could not find `fd` in `os`
   |
note: found an item that was configured out
  --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:187:9
  ::: /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:194:1
   |
   = note: the item is gated here

error[E0432]: unresolved import `message_pump_epoll`
   --> net_process\src\main.rs:367:13
    |
367 |         use message_pump_epoll::{DelayedRunTime, NextWorkInfo};
    |             ^^^^^^^^^^^^^^^^^^ use of unresolved module or unlinked crate `message_pump_epoll`
    |
help: to make use of source file net_process\src\message_pump_epoll.rs, use `mod message_pump_epoll` in this file to declare the module
    |
 16 + mod message_pump_epoll;
    |

For more information about this error, try `rustc --explain E0432`.
error: could not compile `apiclient-net-process` (bin "apiclient-net-process" test) due to 3 previous errors
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
171-   Compiling base64 v0.23.1
172-   Compiling sfv v0.16.1
173-   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
174:error: the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it
175-  --> net_process\src\main.rs:20:1
176-   |
177-20 | / compile_error!(
178-21 | |     "the network process's loop runs on MessagePumpEpoll, Chrome's Linux pump; this OS needs Chrome's own \
179-22 | |      (MessagePumpKqueue on macOS, MessagePumpForIO on Windows) ported beside it"
180-23 | | );
181-   | |_^
182-
183:error[E0432]: unresolved import `std::os::fd`
184-  --> net_process\src\tcp_client_socket.rs:10:14
185-   |
186-10 | use std::os::fd::{AsRawFd, RawFd};
187-   |              ^^ could not find `fd` in `os`
188-   |
189-note: found an item that was configured out
190-  --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:187:9
191-  ::: /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:194:1
192-   |
193-   = note: the item is gated here
194-
195:error[E0432]: unresolved import `message_pump_epoll`
196-   --> net_process\src\main.rs:367:13
197-    |
198-367 |         use message_pump_epoll::{DelayedRunTime, NextWorkInfo};
199-    |             ^^^^^^^^^^^^^^^^^^ use of unresolved module or unlinked crate `message_pump_epoll`
200-    |
201-help: to make use of source file net_process\src\message_pump_epoll.rs, use `mod message_pump_epoll` in this file to declare the module
202-    |
203- 16 + mod message_pump_epoll;
204-    |
205-
206-For more information about this error, try `rustc --explain E0432`.
207:error: could not compile `apiclient-net-process` (bin "apiclient-net-process" test) due to 3 previous errors
208-warning: build failed, waiting for other jobs to finish...
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 101
seconds: 9
```
   Compiling typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
error[E0425]: cannot find function `raise_stop` in module `apiclient_sandbox::platform`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:165:50
    |
165 |                     apiclient_sandbox::platform::raise_stop();
    |                                                  ^^^^^^^^^^ not found in `apiclient_sandbox::platform`

error[E0308]: mismatched types
   --> sandbox\..\..\testing\native\sandbox_probe.rs:294:31
    |
294 |         let mut s = stream_of(inbox.take(&frame[2..]));
    |                     --------- ^^^^^^^^^^^^^^^^^^^^^^^ expected `u64`, found `TcpStream`
    |                     |
    |                     arguments to this function are incorrect
    |
note: function defined here
   --> sandbox\..\..\testing\native\sandbox_probe.rs:256:8
    |
256 |     fn stream_of(raw: apiclient_sandbox::socket::RawSocket) -> std::net::TcpStream {
    |        ^^^^^^^^^ -----------------------------------------

Some errors have detailed explanations: E0308, E0425.
For more information about an error, try `rustc --explain E0308`.
error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 2 previous errors
```
reasons:
```
6-   Compiling block-buffer v0.10.4
7-   Compiling digest v0.10.7
8-   Compiling sha2 v0.10.9
9:error[E0425]: cannot find function `raise_stop` in module `apiclient_sandbox::platform`
10-   --> sandbox\..\..\testing\native\sandbox_probe.rs:165:50
11-    |
12-165 |                     apiclient_sandbox::platform::raise_stop();
13-    |                                                  ^^^^^^^^^^ not found in `apiclient_sandbox::platform`
14-
15:error[E0308]: mismatched types
16-   --> sandbox\..\..\testing\native\sandbox_probe.rs:294:31
17-    |
18-294 |         let mut s = stream_of(inbox.take(&frame[2..]));
19-    |                     --------- ^^^^^^^^^^^^^^^^^^^^^^^ expected `u64`, found `TcpStream`
20-    |                     |
21-    |                     arguments to this function are incorrect
22-    |
23-note: function defined here
24-   --> sandbox\..\..\testing\native\sandbox_probe.rs:256:8
25-    |
26-256 |     fn stream_of(raw: apiclient_sandbox::socket::RawSocket) -> std::net::TcpStream {
27-    |        ^^^^^^^^^ -----------------------------------------
28-
29-Some errors have detailed explanations: E0308, E0425.
30-For more information about an error, try `rustc --explain E0308`.
31:error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 2 previous errors
```

## wire
command: bash -c chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
  && node ../testing/wire_native.mjs --chrome "$chrome" - D:\a\_temp/cft
exit: 127
seconds: 1
```
../testing/ci/chrome_for_testing.sh: line 16: unzip: command not found
```
reasons:
```
```

red steps: 5
