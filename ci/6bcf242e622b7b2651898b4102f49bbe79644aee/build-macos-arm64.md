# Darwin host build
runner: macOS ARM64 (macos26 20261130.0538.1)
revision: 6bcf242e622b7b2651898b4102f49bbe79644aee
run: https://github.com/NDevTK/APIClient/actions/runs/47584418534 attempt 1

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

## curl-impersonate
command: node ../engine/curl_impersonate.mjs
exit: 1
seconds: 9
```
[curl-impersonate] building db4ed810886752e43970e8ef665d2626 from 050900aaeb01946c27362033f9b65033a7e03499 in /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-db4ed810886752e43970e8ef665d2626.8792
[curl-impersonate] ZLIB      sha256 02dd159783677a749c04adbdd02b55b8a2bcc7e054f51b76b549199a916ad584  https://github.com/madler/zlib/releases/download/v1.4/zlib-1.4.tar.gz
[curl-impersonate] ZSTD      sha256 2ba599ae2a257976278e7e71e998433a387bfd18aa7b78678229fd5d84f5e9b8  https://github.com/facebook/zstd/releases/download/v1.6.0/zstd-1.6.0.tar.gz
file:///Users/runner/work/APIClient/APIClient/engine/curl_impersonate.mjs:174
    if (got !== want) throw new Error("[curl-impersonate] " + stem + " from " + url + " hashes " + got + ", pinned " + want);
                            ^

Error: [curl-impersonate] BROTLI from https://github.com/google/brotli/archive/refs/tags/v1.2.1.tar.gz hashes 83f39421639b9f3001b6c7a28864040db8a613acf43b95dd9cff5e57938dea5b, pinned 98d35d11a78dc453aebb7d10c3748f3f73ff78c8267c0dc697b8631f67bf7e8f
    at curlImpersonate (file:///Users/runner/work/APIClient/APIClient/engine/curl_impersonate.mjs:174:29)
    at file:///Users/runner/work/APIClient/APIClient/engine/curl_impersonate.mjs:220:13
    at ModuleJob.run (node:internal/modules/esm/module_job:561:25)
    at async node:internal/modules/esm/loader:647:26
    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:101:5)

Node.js v24.22.3
```
reasons:
```
```

## build
command: cargo build --locked --release -p apiclient-host -p apiclient-net-process
exit: 101
seconds: 265
```
   Compiling core-foundation v0.9.4
   Compiling icu_properties v2.4.0
   Compiling icu_normalizer v2.4.0
   Compiling wasmtime-environ v51.0.0
   Compiling block2 v0.5.1
   Compiling foreign-types-macros v0.2.4
   Compiling bitflags v1.3.2
   Compiling mach2 v0.6.0
   Compiling pin-project-lite v0.2.18
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling foreign-types-shared v0.3.1
   Compiling zmij v1.0.23
   Compiling dispatch v0.2.0
   Compiling tracing-core v0.1.36
   Compiling rustix v1.1.6
   Compiling cfg_aliases v0.2.2
   Compiling winit v0.30.12
   Compiling tracing v0.1.44
   Compiling objc2-foundation v0.2.2
   Compiling foreign-types v0.5.0
   Compiling cranelift-native v0.138.0
   Compiling core-graphics-types v0.1.3
   Compiling cranelift-frontend v0.138.0
   Compiling idna_adapter v1.2.2
   Compiling wasmtime v51.0.0
   Compiling itertools v0.14.0
   Compiling objc2-foundation v0.3.2
   Compiling errno v0.3.15
   Compiling ref-cast v1.0.27
   Compiling raw-window-handle v0.6.2
   Compiling serde_json v1.0.154
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling percent-encoding v2.3.2
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
   Compiling public_suffix v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling form_urlencoded v1.2.3
   Compiling objc2-quartz-core v0.3.2
   Compiling idna v1.1.0
   Compiling rayon v1.12.0
   Compiling core-graphics v0.23.2
   Compiling objc2-app-kit v0.2.2
   Compiling objc2-core-graphics v0.3.2
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling async-trait v0.1.92
   Compiling ref-cast-impl v1.0.27
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
   Compiling once_cell v1.21.4
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling dpi v0.1.2
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling itoa v1.0.19
   Compiling smol_str v0.2.2
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling cursor-icon v1.2.0
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling softbuffer v0.4.8
   Compiling url v2.5.8
   Compiling base64 v0.22.1
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
   Compiling base64 v0.23.1
   Compiling sfv v0.16.1
error: failed to run custom build command for `apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)`

Caused by:
  process didn't exit successfully: `/Users/runner/work/APIClient/APIClient/host/target/release/build/apiclient-net-process-e74c55068e2779c5/build-script-build` (exit status: 101)
  --- stdout
  cargo::rerun-if-env-changed=APICLIENT_REVISION
  cargo::rustc-env=APICLIENT_REVISION=898b7d14fbf3b23d334bc098c44a96c01d9d10cfc10c8996c32ff07e61072956
  cargo::rerun-if-env-changed=APICLIENT_CURL_INCLUDE

  --- stderr

  thread 'main' (45936) panicked at net_process/build.rs:90:9:
  APICLIENT_CURL_INCLUDE is unset: build host/net through testing/wire_native.mjs or engine/native_host.mjs, which name the stack engine/curl_impersonate.mjs builds
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
343-   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
344-   Compiling base64 v0.23.1
345-   Compiling sfv v0.16.1
346:error: failed to run custom build command for `apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)`
347-
348-Caused by:
349-  process didn't exit successfully: `/Users/runner/work/APIClient/APIClient/host/target/release/build/apiclient-net-process-e74c55068e2779c5/build-script-build` (exit status: 101)
350-  --- stdout
351-  cargo::rerun-if-env-changed=APICLIENT_REVISION
352-  cargo::rustc-env=APICLIENT_REVISION=898b7d14fbf3b23d334bc098c44a96c01d9d10cfc10c8996c32ff07e61072956
353-  cargo::rerun-if-env-changed=APICLIENT_CURL_INCLUDE
354-
355-  --- stderr
356-
357:  thread 'main' (45936) panicked at net_process/build.rs:90:9:
358-  APICLIENT_CURL_INCLUDE is unset: build host/net through testing/wire_native.mjs or engine/native_host.mjs, which name the stack engine/curl_impersonate.mjs builds
359-  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
360-warning: build failed, waiting for other jobs to finish...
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
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-host apiclient-host 898b7d14fbf3b23d334bc098c44a96c01d9d10cfc10c8996c32ff07e61072956
exit: 1
seconds: 1
```
-: /Users/runner/work/_temp/built/apiclient-host: No such file or directory
```
reasons:
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-net-process apiclient-net-process 898b7d14fbf3b23d334bc098c44a96c01d9d10cfc10c8996c32ff07e61072956
exit: 1
seconds: 0
```
-: /Users/runner/work/_temp/built/apiclient-net-process: No such file or directory
```
reasons:
```
```

## sandbox selftest
command: /Users/runner/work/_temp/built/apiclient-host --sandbox-selftest
exit: 127
seconds: 0
```
../testing/ci/report.sh: line 24: /Users/runner/work/_temp/built/apiclient-host: No such file or directory
```
reasons:
```
```

red steps: 6
