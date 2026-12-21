# Darwin host build
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: 1b7ede08219e3db29fe367a01da55fa803212fc7
run: https://github.com/NDevTK/APIClient/actions/runs/50909229525 attempt 1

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
seconds: 316
```
   Compiling chacha20 v0.10.2
   Compiling ctr v0.10.1
   Compiling aes v0.9.4
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling shlex v2.0.1
   Compiling find-msvc-tools v0.1.16
   Compiling rayon-core v1.13.0
   Compiling core-foundation-sys v0.8.7
   Compiling apiclient-net-stack v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_stack)
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling either v1.19.0
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling wasmtime-environ v51.0.0
   Compiling core-foundation v0.9.4
   Compiling cc v1.12.0
   Compiling aes-gcm v0.11.1
   Compiling chacha20poly1305 v0.11.0
   Compiling block2 v0.5.1
   Compiling p384 v0.14.0
   Compiling p256 v0.14.0
   Compiling p521 v0.14.0
   Compiling foreign-types-macros v0.2.4
   Compiling tracing-core v0.1.36
   Compiling base64 v0.22.1
   Compiling foreign-types-shared v0.3.1
   Compiling mach2 v0.6.0
   Compiling dispatch v0.2.0
   Compiling rustix v1.1.6
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling pin-project-lite v0.2.18
   Compiling cfg_aliases v0.2.2
   Compiling bitflags v1.3.2
   Compiling zmij v1.0.23
   Compiling core-graphics-types v0.1.3
   Compiling winit v0.30.12
   Compiling tracing v0.1.44
   Compiling objc2-foundation v0.2.2
   Compiling cranelift-native v0.138.0
   Compiling foreign-types v0.5.0
   Compiling wasmtime v51.0.0
   Compiling cranelift-frontend v0.138.0
   Compiling itertools v0.14.0
   Compiling objc2-foundation v0.3.2
   Compiling errno v0.3.15
   Compiling raw-window-handle v0.6.2
   Compiling serde_json v1.0.154
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling ref-cast v1.0.27
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
   Compiling percent-encoding v2.3.2
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling form_urlencoded v1.2.3
   Compiling objc2-quartz-core v0.3.2
   Compiling rayon v1.12.0
   Compiling core-graphics v0.23.2
   Compiling objc2-app-kit v0.2.2
   Compiling objc2-core-graphics v0.3.2
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling async-trait v0.1.92
   Compiling ref-cast-impl v1.0.27
   Compiling once_cell v1.21.4
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling itoa v1.0.19
   Compiling smol_str v0.2.2
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling cursor-icon v1.2.0
   Compiling dpi v0.1.2
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
   Compiling softbuffer v0.4.8
   Compiling url v2.5.8
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
   Compiling base64 v0.23.1
   Compiling sfv v0.16.1
    Finished `release` profile [optimized + debuginfo] target(s) in 5m 15s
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
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-host apiclient-host 32454dc95b3b1997eddfd5ec201777b553b71bc55e29bcc179a79a8d2947ffcc
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-net-process apiclient-net-process 32454dc95b3b1997eddfd5ec201777b553b71bc55e29bcc179a79a8d2947ffcc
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
@PROCESS {"role":"engine","zone_pid":9037,"pids":[9046]}
@ENDED {"role":"engine","zone_pid":9037,"pids":[9046],"exit":"code","status":0}
sandbox selftest: the engine role started, sealed and ended Code(0)
```

red steps: 0
