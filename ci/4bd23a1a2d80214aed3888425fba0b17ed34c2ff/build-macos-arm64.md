# Darwin host build
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: 4bd23a1a2d80214aed3888425fba0b17ed34c2ff
run: https://github.com/NDevTK/APIClient/actions/runs/50641393851 attempt 1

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
seconds: 206
```
   Compiling foreign-types-macros v0.2.4
   Compiling zmij v1.0.23
   Compiling base64 v0.22.1
   Compiling tracing-core v0.1.36
   Compiling rustix v1.1.6
   Compiling mach2 v0.6.0
   Compiling cfg_aliases v0.2.2
   Compiling foreign-types-shared v0.3.1
   Compiling pin-project-lite v0.2.18
   Compiling bitflags v1.3.2
   Compiling dispatch v0.2.0
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling objc2-foundation v0.2.2
   Compiling core-graphics-types v0.1.3
   Compiling tracing v0.1.44
   Compiling foreign-types v0.5.0
   Compiling winit v0.30.12
   Compiling cranelift-native v0.138.0
   Compiling wasmtime v51.0.0
   Compiling itertools v0.14.0
   Compiling cranelift-frontend v0.138.0
   Compiling objc2-foundation v0.3.2
   Compiling errno v0.3.15
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
   Compiling raw-window-handle v0.6.2
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling percent-encoding v2.3.2
   Compiling serde_json v1.0.154
   Compiling ref-cast v1.0.27
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling form_urlencoded v1.2.3
   Compiling objc2-quartz-core v0.3.2
   Compiling rayon v1.12.0
   Compiling core-graphics v0.23.2
   Compiling objc2-app-kit v0.2.2
   Compiling objc2-core-graphics v0.3.2
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling ref-cast-impl v1.0.27
   Compiling async-trait v0.1.92
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling itoa v1.0.19
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling dpi v0.1.2
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
   Compiling smol_str v0.2.2
   Compiling cursor-icon v1.2.0
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling once_cell v1.21.4
   Compiling softbuffer v0.4.8
   Compiling url v2.5.8
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
   Compiling base64 v0.23.1
   Compiling sfv v0.16.1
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
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
436-   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
437-   Compiling base64 v0.23.1
438-   Compiling sfv v0.16.1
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
460:error: could not compile `apiclient-net-process` (bin "apiclient-net-process") due to 2 previous errors
461-warning: build failed, waiting for other jobs to finish...
```

## no probe feature
command: bash -c t="$(cargo tree --locked -e features -p apiclient-host -p apiclient-net-process \
  -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"
exit: 0
seconds: 0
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
```

## apiclient-host --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-host apiclient-host 9acc4b245f49c2c1348d87a60586df14ed6e458e35c0afbb8d7caecf5ce7d351
exit: 1
seconds: 0
```
-: /Users/runner/work/_temp/built/apiclient-host: No such file or directory
```
reasons:
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-net-process apiclient-net-process 9acc4b245f49c2c1348d87a60586df14ed6e458e35c0afbb8d7caecf5ce7d351
exit: 1
seconds: 0
```
-: /Users/runner/work/_temp/built/apiclient-net-process: No such file or directory
```
reasons:
```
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
```

red steps: 5
