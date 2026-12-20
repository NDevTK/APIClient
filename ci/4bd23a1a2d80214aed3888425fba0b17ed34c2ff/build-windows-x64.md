# MINGW64_NT-10.0-26100 host build
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 4bd23a1a2d80214aed3888425fba0b17ed34c2ff
run: https://github.com/NDevTK/APIClient/actions/runs/50641393851 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 2
```
info: syncing channel updates for 1.97.0-x86_64-pc-windows-msvc
info: latest update on 2026-07-09 for version 1.97.0 (2d8144b78 2026-07-07)
info: downloading 2 components
rustc 1.97.0 (2d8144b78 2026-07-07)
binary: rustc
commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3
commit-date: 2026-07-07
host: x86_64-pc-windows-msvc
release: 1.97.0
LLVM version: 22.1.6
```

## build
command: cargo build --locked --release -p apiclient-host -p apiclient-net-process
exit: 101
seconds: 467
```
   Compiling libc v0.2.191
   Compiling pin-project-lite v0.2.18
   Compiling cfg_aliases v0.2.2
   Compiling tracing-core v0.1.36
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling base64 v0.22.1
   Compiling tracing v0.1.44
   Compiling winit v0.30.12
   Compiling windows-targets v0.52.6
   Compiling wasmtime v51.0.0
   Compiling itertools v0.14.0
   Compiling cranelift-frontend v0.138.0
   Compiling cranelift-native v0.138.0
   Compiling ref-cast v1.0.27
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
   Compiling raw-window-handle v0.6.2
   Compiling serde_json v1.0.154
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling percent-encoding v2.3.2
   Compiling form_urlencoded v1.2.3
   Compiling rayon v1.12.0
   Compiling windows-sys v0.52.0
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling ref-cast-impl v1.0.27
   Compiling async-trait v0.1.92
   Compiling smol_str v0.2.2
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling once_cell v1.21.4
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling dpi v0.1.2
   Compiling itoa v1.0.19
   Compiling unicode-segmentation v1.13.3
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling cursor-icon v1.2.0
   Compiling url v2.5.8
   Compiling softbuffer v0.4.8
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
   Compiling base64 v0.23.1
   Compiling sfv v0.16.1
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
```
reasons:
```
398-   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
399-   Compiling base64 v0.23.1
400-   Compiling sfv v0.16.1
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
```

## no probe feature
command: bash -c t="$(cargo tree --locked -e features -p apiclient-host -p apiclient-net-process \
  -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"
exit: 0
seconds: 1
```
```

## copy
command: cp target/release/apiclient-host.exe target/release/apiclient-net-process.exe D:\a\_temp/built/
exit: 1
seconds: 0
```
cp: cannot stat 'target/release/apiclient-host.exe': No such file or directory
cp: cannot stat 'target/release/apiclient-net-process.exe': No such file or directory
```
reasons:
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-host.exe apiclient-host 9acc4b245f49c2c1348d87a60586df14ed6e458e35c0afbb8d7caecf5ce7d351
exit: 1
seconds: 1
```
-: line 1: D:\a\_temp/built/apiclient-host.exe: No such file or directory
```
reasons:
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-net-process.exe apiclient-net-process 9acc4b245f49c2c1348d87a60586df14ed6e458e35c0afbb8d7caecf5ce7d351
exit: 1
seconds: 0
```
-: line 1: D:\a\_temp/built/apiclient-net-process.exe: No such file or directory
```
reasons:
```
```

## sandbox selftest
command: D:\a\_temp/built/apiclient-host.exe --sandbox-selftest --net-process D:\a\_temp/built/apiclient-net-process.exe
exit: 127
seconds: 0
```
../testing/ci/report.sh: line 24: D:\a\_temp/built/apiclient-host.exe: No such file or directory
```
reasons:
```
```

red steps: 5
