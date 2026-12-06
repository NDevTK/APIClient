# MINGW64_NT-10.0-26100 host build
runner: Windows X64 (win25-vs2026 20261129.326.1)
revision: 8c661b46c9c221cf772e7438948c85a696f8ff94
run: https://github.com/NDevTK/APIClient/actions/runs/47586399060 attempt 1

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

## curl-impersonate
command: node ../engine/curl_impersonate.mjs
exit: 1
seconds: 51
```
[curl-impersonate] building a3607f92732444d33692ce6330fe0a7e from 050900aaeb01946c27362033f9b65033a7e03499 in C:\o\curl-impersonate-work-a3607f92732444d33692ce6330fe0a7e.7308
[curl-impersonate] ZLIB      sha256 02dd159783677a749c04adbdd02b55b8a2bcc7e054f51b76b549199a916ad584  https://github.com/madler/zlib/releases/download/v1.4/zlib-1.4.tar.gz
[curl-impersonate] ZSTD      sha256 2ba599ae2a257976278e7e71e998433a387bfd18aa7b78678229fd5d84f5e9b8  https://github.com/facebook/zstd/releases/download/v1.6.0/zstd-1.6.0.tar.gz
[curl-impersonate] BROTLI    sha256 98d35d11a78dc453aebb7d10c3748f3f73ff78c8267c0dc697b8631f67bf7e8f  https://github.com/google/brotli/archive/refs/tags/v1.2.1.tar.gz
[curl-impersonate] BORINGSSL sha256 347252dad6dc613ecb62d4d72f47d21d3f64ad9a2bbf5770f18de7a0e60e5361  https://github.com/google/boringssl/archive/156c7b75ae9b8c3b3f847acf264f17594c3859fb.zip
[curl-impersonate] NGHTTP2   sha256 607b174554d22a828bc532d1d734fe0f729b5d5ed207f2f12e96a62e83f29c55  https://github.com/nghttp2/nghttp2/releases/download/v1.63.0/nghttp2-1.63.0.tar.bz2
[curl-impersonate] NGTCP2    sha256 871ec97ad86803cf312901b0c393b0ee70163e25a87c9b2894d1234341ce4e97  https://github.com/ngtcp2/ngtcp2/releases/download/v1.20.0/ngtcp2-1.20.0.tar.bz2
[curl-impersonate] NGHTTP3   sha256 c6c491a52804814098e446630e6efc459afc0d3da7952ffe6cbdc0b3f99b2b62  https://github.com/ngtcp2/nghttp3/releases/download/v1.15.0/nghttp3-1.15.0.tar.bz2
[curl-impersonate] CARES     sha256 9364b70a12eb59a06830fb488d9357f90100dff0d98b23ea3593a183d43e6f2f  https://github.com/c-ares/c-ares/releases/download/v1.34.9/c-ares-1.34.9.tar.gz
[curl-impersonate] CURL      sha256 d0605d5883124ef5ae64c6d2b307e1417c482b362583b57491fdf37d9a99a792  https://github.com/curl/curl/archive/curl-8_23_0.tar.gz
-- The C compiler identification is Clang 20.1.8 with MSVC-like command-line
-- The CXX compiler identification is Clang 20.1.8 with MSVC-like command-line
-- Detecting C compiler ABI info
-- Detecting C compiler ABI info - done
-- Check for working C compiler: C:/Program Files/LLVM/bin/clang-cl.exe - skipped
-- Detecting C compile features
-- Detecting C compile features - done
-- Detecting CXX compiler ABI info
-- Detecting CXX compiler ABI info - done
-- Check for working CXX compiler: C:/Program Files/LLVM/bin/clang-cl.exe - skipped
-- Detecting CXX compile features
-- Detecting CXX compile features - done
-- curl-impersonate version: 050900aae
-- Configuring incomplete, errors occurred!
file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:36
    throw new Error("[curl-impersonate] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") +
          ^

Error: [curl-impersonate] cmake configure failed (rc=1)
CMake Error at CMakeLists.txt:80 (set):
  Syntax error in cmake code at

    C:/o/curl-impersonate-work-a3607f92732444d33692ce6330fe0a7e.7308/src/CMakeLists.txt:80

  when parsing string

    C:\o\curl-impersonate-work-a3607f92732444d33692ce6330fe0a7e.7308\dl\zlib-1.4.tar.gz

  Invalid character escape '\o'.



    at must (file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:36:11)
    at curlImpersonate (file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:219:3)
    at file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:252:13
    at ModuleJob.run (node:internal/modules/esm/module_job:343:25)
    at async onImport.tracePromise.__proto__ (node:internal/modules/esm/loader:681:26)
    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:117:5)

Node.js v22.23.5
```
reasons:
```
```

## build
command: cargo build --locked --release -p apiclient-host -p apiclient-net-process
exit: 101
seconds: 355
```
   Compiling windows_x86_64_msvc v0.52.6
   Compiling wasm-encoder v0.263.0
   Compiling wasmprinter v0.263.0
   Compiling object v0.40.0
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling find-msvc-tools v0.1.16
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling either v1.19.0
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling shlex v2.0.1
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling rayon-core v1.13.0
   Compiling wasmtime-environ v51.0.0
   Compiling cc v1.12.0
   Compiling icu_normalizer v2.4.0
   Compiling icu_properties v2.4.0
   Compiling pin-project-lite v0.2.18
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling libc v0.2.191
   Compiling cfg_aliases v0.2.2
   Compiling zmij v1.0.23
   Compiling tracing-core v0.1.36
   Compiling tracing v0.1.44
   Compiling winit v0.30.12
   Compiling windows-targets v0.52.6
   Compiling idna_adapter v1.2.2
   Compiling wasmtime v51.0.0
   Compiling itertools v0.14.0
   Compiling raw-window-handle v0.6.2
   Compiling ref-cast v1.0.27
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling serde_json v1.0.154
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
   Compiling percent-encoding v2.3.2
   Compiling form_urlencoded v1.2.3
   Compiling idna v1.1.0
   Compiling rayon v1.12.0
   Compiling windows-sys v0.52.0
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling async-trait v0.1.92
   Compiling ref-cast-impl v1.0.27
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling smol_str v0.2.2
   Compiling unicode-segmentation v1.13.3
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling itoa v1.0.19
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling once_cell v1.21.4
   Compiling dpi v0.1.2
   Compiling cursor-icon v1.2.0
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
   Compiling cranelift-native v0.138.0
   Compiling cranelift-frontend v0.138.0
   Compiling url v2.5.8
   Compiling softbuffer v0.4.8
   Compiling base64 v0.22.1
   Compiling base64 v0.23.1
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
error: failed to run custom build command for `apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)`

Caused by:
  process didn't exit successfully: `D:\a\APIClient\APIClient\host\target\release\build\apiclient-net-process-da5845f30a901a4a\build-script-build` (exit code: 101)
  --- stdout
  cargo::rerun-if-env-changed=APICLIENT_REVISION
  cargo::rustc-env=APICLIENT_REVISION=eb62b0a99fc26287052303fe604ada5f58b17b0f52bef408ebfe40d4d654a211
  cargo::rerun-if-env-changed=APICLIENT_CURL_INCLUDE

  --- stderr

  thread 'main' (8964) panicked at net_process\build.rs:90:9:
  APICLIENT_CURL_INCLUDE is unset: build host/net through testing/wire_native.mjs or engine/native_host.mjs, which name the stack engine/curl_impersonate.mjs builds
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
305-   Compiling base64 v0.23.1
306-   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
307-   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
308:error: failed to run custom build command for `apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)`
309-
310-Caused by:
311-  process didn't exit successfully: `D:\a\APIClient\APIClient\host\target\release\build\apiclient-net-process-da5845f30a901a4a\build-script-build` (exit code: 101)
312-  --- stdout
313-  cargo::rerun-if-env-changed=APICLIENT_REVISION
314-  cargo::rustc-env=APICLIENT_REVISION=eb62b0a99fc26287052303fe604ada5f58b17b0f52bef408ebfe40d4d654a211
315-  cargo::rerun-if-env-changed=APICLIENT_CURL_INCLUDE
316-
317-  --- stderr
318-
319:  thread 'main' (8964) panicked at net_process\build.rs:90:9:
320-  APICLIENT_CURL_INCLUDE is unset: build host/net through testing/wire_native.mjs or engine/native_host.mjs, which name the stack engine/curl_impersonate.mjs builds
321-  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
322-warning: build failed, waiting for other jobs to finish...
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
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-host.exe apiclient-host eb62b0a99fc26287052303fe604ada5f58b17b0f52bef408ebfe40d4d654a211
exit: 1
seconds: 0
```
-: line 1: D:\a\_temp/built/apiclient-host.exe: No such file or directory
```
reasons:
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-net-process.exe apiclient-net-process eb62b0a99fc26287052303fe604ada5f58b17b0f52bef408ebfe40d4d654a211
exit: 1
seconds: 0
```
-: line 1: D:\a\_temp/built/apiclient-net-process.exe: No such file or directory
```
reasons:
```
```

## sandbox selftest
command: D:\a\_temp/built/apiclient-host.exe --sandbox-selftest
exit: 127
seconds: 1
```
../testing/ci/report.sh: line 24: D:\a\_temp/built/apiclient-host.exe: No such file or directory
```
reasons:
```
```

red steps: 6
