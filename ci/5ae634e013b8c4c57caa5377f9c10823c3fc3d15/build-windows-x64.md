# MINGW64_NT-10.0-26100 host build
runner: Windows X64 (win25-vs2026 20261129.326.1)
revision: 5ae634e013b8c4c57caa5377f9c10823c3fc3d15
run: https://github.com/NDevTK/APIClient/actions/runs/47582842886 attempt 1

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

## build
command: cargo build --locked --release -p apiclient-host
exit: 0
seconds: 309
```
   Compiling utf8_iter v1.1.0
   Compiling winapi-util v0.1.11
   Compiling potential_utf v0.1.6
   Compiling zerotrie v0.2.5
   Compiling semver v1.0.28
   Compiling icu_properties_data v2.4.0
   Compiling icu_normalizer_data v2.4.0
   Compiling crossbeam-epoch v0.9.21
   Compiling wasmparser v0.263.0
   Compiling icu_provider v2.4.0
   Compiling icu_collections v2.4.0
   Compiling termcolor v1.4.1
   Compiling leb128fmt v0.1.0
   Compiling windows_x86_64_msvc v0.52.6
   Compiling crossbeam-deque v0.8.8
   Compiling wasm-encoder v0.263.0
   Compiling wasmprinter v0.263.0
   Compiling object v0.40.0
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling either v1.19.0
   Compiling shlex v2.0.1
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling find-msvc-tools v0.1.16
   Compiling rayon-core v1.13.0
   Compiling cc v1.12.0
   Compiling wasmtime-environ v51.0.0
   Compiling icu_normalizer v2.4.0
   Compiling icu_properties v2.4.0
   Compiling pin-project-lite v0.2.18
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling cfg_aliases v0.2.2
   Compiling zmij v1.0.23
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling tracing-core v0.1.36
   Compiling libc v0.2.191
   Compiling tracing v0.1.44
   Compiling winit v0.30.12
   Compiling windows-targets v0.52.6
   Compiling idna_adapter v1.2.2
   Compiling wasmtime v51.0.0
   Compiling itertools v0.14.0
   Compiling serde_json v1.0.154
   Compiling ref-cast v1.0.27
   Compiling raw-window-handle v0.6.2
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling percent-encoding v2.3.2
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
   Compiling form_urlencoded v1.2.3
   Compiling idna v1.1.0
   Compiling rayon v1.12.0
   Compiling windows-sys v0.52.0
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling ref-cast-impl v1.0.27
   Compiling async-trait v0.1.92
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling unicode-segmentation v1.13.3
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
   Compiling cursor-icon v1.2.0
   Compiling itoa v1.0.19
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling smol_str v0.2.2
   Compiling dpi v0.1.2
   Compiling once_cell v1.21.4
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling url v2.5.8
   Compiling softbuffer v0.4.8
   Compiling base64 v0.22.1
   Compiling base64 v0.23.1
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
   Compiling sfv v0.16.1
   Compiling cranelift-frontend v0.138.0
   Compiling cranelift-native v0.138.0
    Finished `release` profile [optimized + debuginfo] target(s) in 5m 08s
```

## copy
command: cp target/release/apiclient-host.exe D:\a\_temp/built/
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "apiclient-host $2" ] - D:\a\_temp/built/apiclient-host.exe 139f865a436734dc0905980bb7c883e27e20482cf341388cc01311478310e177
exit: 0
seconds: 0
```
```

## sandbox selftest
command: D:\a\_temp/built/apiclient-host.exe --sandbox-selftest
exit: 1
seconds: 0
```
sandbox selftest: the engine process closed its channel (the engine process ended: Terminated(-1073741502))
```
reasons:
```
```

red steps: 1
