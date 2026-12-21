# Darwin host build
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: fedb4cf5636dbf97f5091ac4efcd48dca745fac0
run: https://github.com/NDevTK/APIClient/actions/runs/50900785693 attempt 1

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
exit: 0
seconds: 343
```
   Compiling mach2 v0.6.0
   Compiling foreign-types-shared v0.3.1
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling pin-project-lite v0.2.18
   Compiling zmij v1.0.23
   Compiling cfg_aliases v0.2.2
   Compiling tracing-core v0.1.36
   Compiling bitflags v1.3.2
   Compiling core-graphics-types v0.1.3
   Compiling tracing v0.1.44
   Compiling winit v0.30.12
   Compiling foreign-types v0.5.0
   Compiling cranelift-native v0.138.0
warning: use of deprecated function `libc::mach_task_self`: Use the `mach2` crate instead
  --> net_stack/src/base/message_loop/message_pump_kqueue.rs:90:38
   |
90 |             mach_port_mod_refs(libc::mach_task_self(), self.0, MACH_PORT_RIGHT_RECEIVE, -1)
   |                                      ^^^^^^^^^^^^^^
   |
   = note: `#[warn(deprecated)]` on by default

warning: use of deprecated function `libc::mach_task_self`: Use the `mach2` crate instead
   --> net_stack/src/base/message_loop/message_pump_kqueue.rs:244:38
    |
244 |             mach_port_allocate(libc::mach_task_self(), MACH_PORT_RIGHT_RECEIVE, &mut port)
    |                                      ^^^^^^^^^^^^^^

warning: field `wakeup_buffer` is never read
   --> net_stack/src/base/message_loop/message_pump_kqueue.rs:196:5
    |
191 | pub struct MessagePumpKqueue {
    |            ----------------- field in this struct
...
196 |     wakeup_buffer: Box<UnsafeCell<MachMsgEmptyRcv>>,
    |     ^^^^^^^^^^^^^
    |
    = note: `#[warn(dead_code)]` (part of `#[warn(unused)]`) on by default

   Compiling objc2-foundation v0.2.2
   Compiling wasmtime v51.0.0
   Compiling itertools v0.14.0
   Compiling cranelift-frontend v0.138.0
   Compiling objc2-foundation v0.3.2
   Compiling errno v0.3.15
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
   Compiling raw-window-handle v0.6.2
   Compiling ref-cast v1.0.27
   Compiling percent-encoding v2.3.2
   Compiling serde_json v1.0.154
   Compiling form_urlencoded v1.2.3
   Compiling objc2-quartz-core v0.3.2
   Compiling rayon v1.12.0
   Compiling objc2-app-kit v0.2.2
   Compiling core-graphics v0.23.2
warning: `apiclient-net-stack` (lib) generated 3 warnings
   Compiling objc2-core-graphics v0.3.2
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling async-trait v0.1.92
   Compiling ref-cast-impl v1.0.27
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
   Compiling cursor-icon v1.2.0
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling dpi v0.1.2
   Compiling smol_str v0.2.2
   Compiling once_cell v1.21.4
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling itoa v1.0.19
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling softbuffer v0.4.8
   Compiling url v2.5.8
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
   Compiling base64 v0.23.1
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
   Compiling sfv v0.16.1
    Finished `release` profile [optimized + debuginfo] target(s) in 5m 42s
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
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-host apiclient-host 2d2f61f61e191a10690d703dc60439a14fca084169851b6dfee89b528ec140ef
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-net-process apiclient-net-process 2d2f61f61e191a10690d703dc60439a14fca084169851b6dfee89b528ec140ef
exit: 0
seconds: 0
```
```

## sandbox selftest
command: /Users/runner/work/_temp/built/apiclient-host --sandbox-selftest --net-process /Users/runner/work/_temp/built/apiclient-net-process
exit: 0
seconds: 0
```
sandbox selftest: network role: socket=1 lookup=Uncategorized | zone socket and lookup of example.com: ok | Code(0) | holds
@PROCESS {"role":"engine","zone_pid":8579,"pids":[8581]}
@ENDED {"role":"engine","zone_pid":8579,"pids":[8581],"exit":"code","status":0}
sandbox selftest: the engine role started, sealed and ended Code(0)
```

red steps: 0
