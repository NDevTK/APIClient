# MINGW64_NT-10.0-26100 host build
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: b21541c8bb866c25d8cb2505495e30cab960ee98
run: https://github.com/NDevTK/APIClient/actions/runs/51447172128 attempt 1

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

## engine compiler
command: cargo build --locked --release -p apiclient-host -p apiclient-net-process -p apiclient-engine --bin compile-engine
exit: 0
seconds: 362
```
   Compiling cranelift-srcgen v0.138.0
   Compiling cranelift-assembler-x64-meta v0.138.0
   Compiling hashbrown v0.17.2
   Compiling typenum v1.20.1
   Compiling thiserror v2.0.21
   Compiling cfg-if v1.0.5
   Compiling cranelift-isle v0.138.0
   Compiling cranelift-bitset v0.138.0
   Compiling windows-link v0.2.1
   Compiling equivalent v1.0.3
   Compiling log v0.4.35
   Compiling indexmap v2.14.2
   Compiling windows-sys v0.61.2
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling heck v0.5.0
   Compiling target-lexicon v0.13.6
   Compiling cranelift-codegen-shared v0.138.0
   Compiling serde_derive v1.0.229
   Compiling pulley-macros v51.0.0
   Compiling thiserror-impl v2.0.21
   Compiling pulley-interpreter v51.0.0
   Compiling cobs v0.3.0
   Compiling digest v0.10.7
   Compiling cranelift-assembler-x64 v0.138.0
   Compiling hashbrown v0.16.1
   Compiling cranelift-codegen-meta v0.138.0
   Compiling smallvec v1.16.6
   Compiling allocator-api2 v0.2.22
   Compiling fnv v1.0.7
   Compiling cpufeatures v0.2.17
   Compiling cranelift-entity v0.138.0
   Compiling sha2 v0.10.9
   Compiling cranelift-bforest v0.138.0
   Compiling gimli v0.33.0
   Compiling bumpalo v3.20.4
   Compiling postcard v1.2.0
   Compiling cranelift-codegen v0.138.0
   Compiling arbitrary v1.5.0
   Compiling crossbeam-utils v0.8.23
   Compiling crc32fast v1.5.6
   Compiling rustc-hash v2.1.3
   Compiling anyhow v1.0.105
   Compiling regalloc2 v0.15.3
   Compiling cranelift-control v0.138.0
   Compiling winapi-util v0.1.11
   Compiling semver v1.0.28
   Compiling bitflags v2.13.2
   Compiling crossbeam-epoch v0.9.21
   Compiling wasmparser v0.263.0
   Compiling termcolor v1.4.1
   Compiling crossbeam-deque v0.8.8
   Compiling leb128fmt v0.1.0
   Compiling memchr v2.8.3
   Compiling object v0.40.0
   Compiling wasm-encoder v0.263.0
   Compiling wasmprinter v0.263.0
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling either v1.19.0
   Compiling find-msvc-tools v0.1.16
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling shlex v2.0.1
   Compiling rayon-core v1.13.0
   Compiling cc v1.12.0
   Compiling wasmtime-environ v51.0.0
   Compiling libc v0.2.191
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling wasmtime v51.0.0
   Compiling itertools v0.14.0
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling rayon v1.12.0
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling async-trait v0.1.92
   Compiling once_cell v1.21.4
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling cranelift-native v0.138.0
   Compiling cranelift-frontend v0.138.0
    Finished `release` profile [optimized + debuginfo] target(s) in 6m 00s
```

## engine module
command: bash -c "$1" "$2/qjs.wasm" "$3/store" "$3/qjs.cwasm" > "$3/module" && cat "$3/module" - target/release/compile-engine.exe D:\a\_temp/engine D:\a\_temp/built
exit: 0
seconds: 26
```
46c0a8122af24ed9c97d20518f16b917b75c116815b3a8e03528a3e394f8796e 5b1faf04b13641115273b03b41418b698ae8e2c28b28481987210f627e5109bc
```

## build
command: cargo build --locked --release -p apiclient-host -p apiclient-net-process
exit: 0
seconds: 183
```
   Compiling tinystr v0.8.5
   Compiling utf_types v1.0.0
   Compiling litemap v0.8.3
   Compiling writeable v0.6.4
   Compiling utf8_iter v1.1.0
   Compiling potential_utf v0.1.6
   Compiling icu_locale_core v2.4.0
   Compiling zerotrie v0.2.5
   Compiling sec1 v0.8.1
   Compiling hkdf v0.13.0
   Compiling icu_properties_data v2.3.0
   Compiling icu_normalizer_data v2.3.0
   Compiling primefield v0.14.0
   Compiling elliptic-curve v0.14.3
   Compiling icu_provider v2.4.0
   Compiling icu_collections v2.3.0
   Compiling cipher v0.5.2
   Compiling universal-hash v0.6.1
   Compiling wnaf v0.14.1
   Compiling rfc6979 v0.6.0
   Compiling signature v3.0.0
   Compiling icu_properties v2.3.0
   Compiling ecdsa v0.17.0
   Compiling icu_normalizer v2.3.0
   Compiling primeorder v0.14.0
   Compiling sha2 v0.11.3
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
   Compiling idna_adapter v1.2.2
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling getrandom v0.4.3
   Compiling windows_x86_64_msvc v0.52.6
   Compiling ghash v0.6.0
   Compiling idna v1.1.0
   Compiling poly1305 v0.9.1
   Compiling aes v0.9.4
   Compiling ctr v0.10.1
   Compiling chacha20 v0.10.2
   Compiling apiclient-net-stack v0.0.0 (D:\a\APIClient\APIClient\host\net_stack)
   Compiling chacha20poly1305 v0.11.0
   Compiling aes-gcm v0.11.1
   Compiling p521 v0.14.0
   Compiling p256 v0.14.0
   Compiling p384 v0.14.0
   Compiling base64 v0.22.1
   Compiling zmij v1.0.23
   Compiling cfg_aliases v0.2.2
   Compiling tracing-core v0.1.36
   Compiling pin-project-lite v0.2.18
   Compiling tracing v0.1.44
   Compiling winit v0.30.12
   Compiling windows-targets v0.52.6
   Compiling raw-window-handle v0.6.2
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling serde_json v1.0.154
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
   Compiling ref-cast v1.0.27
   Compiling percent-encoding v2.3.2
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling form_urlencoded v1.2.3
   Compiling windows-sys v0.52.0
   Compiling ref-cast-impl v1.0.27
   Compiling unicode-segmentation v1.13.3
   Compiling smol_str v0.2.2
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling dpi v0.1.2
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling cursor-icon v1.2.0
   Compiling itoa v1.0.19
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling url v2.5.8
   Compiling softbuffer v0.4.8
   Compiling base64 v0.23.1
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
   Compiling sfv v0.16.1
    Finished `release` profile [optimized + debuginfo] target(s) in 3m 02s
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
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-host.exe apiclient-host ec92184886a482f8ec5f65c53603342edb22d79c2bac961e905f38020f7caf92
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-net-process.exe apiclient-net-process ec92184886a482f8ec5f65c53603342edb22d79c2bac961e905f38020f7caf92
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
@PROCESS {"role":"engine","zone_pid":6352,"pids":[1708]}
@ENDED {"role":"engine","zone_pid":6352,"pids":[1708],"exit":"code","status":0}
sandbox selftest: the engine role started, sealed and ended Code(0)
```

red steps: 0
