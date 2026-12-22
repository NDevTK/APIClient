# MINGW64_NT-10.0-26100 host build
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 823065352eed4b1f5a220d21ae5bb352f7651ea8
run: https://github.com/NDevTK/APIClient/actions/runs/51098956617 attempt 1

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
exit: 0
seconds: 392
```
   Compiling wasmparser v0.263.0
   Compiling termcolor v1.4.1
   Compiling idna_adapter v1.2.2
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling leb128fmt v0.1.0
   Compiling getrandom v0.4.3
   Compiling crossbeam-deque v0.8.8
   Compiling windows_x86_64_msvc v0.52.6
   Compiling wasm-encoder v0.263.0
   Compiling wasmprinter v0.263.0
   Compiling ghash v0.6.0
   Compiling object v0.40.0
   Compiling idna v1.1.0
   Compiling poly1305 v0.9.1
   Compiling chacha20 v0.10.2
   Compiling ctr v0.10.1
   Compiling aes v0.9.4
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling shlex v2.0.1
   Compiling either v1.19.0
   Compiling find-msvc-tools v0.1.16
   Compiling apiclient-net-stack v0.0.0 (D:\a\APIClient\APIClient\host\net_stack)
   Compiling rayon-core v1.13.0
   Compiling cc v1.12.0
   Compiling aes-gcm v0.11.1
   Compiling wasmtime-environ v51.0.0
   Compiling chacha20poly1305 v0.11.0
   Compiling p521 v0.14.0
   Compiling p256 v0.14.0
   Compiling p384 v0.14.0
   Compiling cfg_aliases v0.2.2
   Compiling tracing-core v0.1.36
   Compiling zmij v1.0.23
   Compiling base64 v0.22.1
   Compiling pin-project-lite v0.2.18
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling tracing v0.1.44
   Compiling winit v0.30.12
   Compiling windows-targets v0.52.6
   Compiling wasmtime v51.0.0
   Compiling itertools v0.14.0
   Compiling percent-encoding v2.3.2
   Compiling ref-cast v1.0.27
   Compiling raw-window-handle v0.6.2
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
   Compiling serde_json v1.0.154
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling form_urlencoded v1.2.3
   Compiling rayon v1.12.0
   Compiling windows-sys v0.52.0
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling async-trait v0.1.92
   Compiling ref-cast-impl v1.0.27
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling unicode-segmentation v1.13.3
   Compiling dpi v0.1.2
   Compiling itoa v1.0.19
   Compiling cursor-icon v1.2.0
   Compiling smol_str v0.2.2
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
   Compiling once_cell v1.21.4
   Compiling cranelift-frontend v0.138.0
   Compiling cranelift-native v0.138.0
   Compiling url v2.5.8
   Compiling softbuffer v0.4.8
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
   Compiling base64 v0.23.1
   Compiling sfv v0.16.1
    Finished `release` profile [optimized + debuginfo] target(s) in 6m 30s
```

## no probe feature
command: bash -c t="$(cargo tree --locked -e features -p apiclient-host -p apiclient-net-process \
  -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"
exit: 0
seconds: 0
```
```

## copy
command: cp target/release/apiclient-host.exe target/release/apiclient-net-process.exe D:\a\_temp/built/
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-host.exe apiclient-host e77e23f08ec24355527ee17bf27c4769cae7a14f5cdd7ed193942bb22a39b8eb
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-net-process.exe apiclient-net-process e77e23f08ec24355527ee17bf27c4769cae7a14f5cdd7ed193942bb22a39b8eb
exit: 0
seconds: 0
```
```

## sandbox selftest
command: D:\a\_temp/built/apiclient-host.exe --sandbox-selftest --net-process D:\a\_temp/built/apiclient-net-process.exe
exit: 0
seconds: 0
```
sandbox selftest: network role: socket=10013 lookup=11003 | zone socket and lookup of example.com: ok | Code(0) | holds
@PROCESS {"role":"engine","zone_pid":7176,"pids":[4112]}
@ENDED {"role":"engine","zone_pid":7176,"pids":[4112],"exit":"code","status":0}
sandbox selftest: the engine role started, sealed and ended Code(0)
```

red steps: 0
