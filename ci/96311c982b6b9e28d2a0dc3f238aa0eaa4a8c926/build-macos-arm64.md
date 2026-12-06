# Darwin host build
runner: macOS ARM64 (macos26 20261130.0538.1)
revision: 96311c982b6b9e28d2a0dc3f238aa0eaa4a8c926
run: https://github.com/NDevTK/APIClient/actions/runs/47623418281 attempt 1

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
exit: 0
seconds: 210
```
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/libcurl-impersonate.dylib
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/libcurl-impersonate.4.dylib
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/stdcheaders.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/header.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/options.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/mprintf.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/easy.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/curl.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/websockets.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/curlver.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/system.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/typecheck-gcc.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/multi.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl/urlapi.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/include/curl-impersonate/webcrypto.h
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libcrypto.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libngtcp2.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libz.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libbrotlienc.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libnghttp2.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libbrotlidec.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libngtcp2_crypto_boringssl.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libbrotlicommon.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libcares.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libssl.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libzstd.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/curl-impersonate/libnghttp3.a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/lib/pkgconfig/libcurl-impersonate.pc
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl-impersonate-config
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome100
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome101
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome104
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome107
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome110
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome116
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome119
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome120
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome123
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome124
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome131
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome131_android
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome133a
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome136
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome142
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome145
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome146
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome150
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome151
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome151_macos
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome152
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome152_macos
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome99
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_chrome99_android
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_edge101
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_edge99
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_firefox133
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_firefox135
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_firefox144
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_firefox147
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_firefox153
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_firefox154
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_firefox155
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari153
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari155
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari170
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari172_ios
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari180
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari180_ios
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari184
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari184_ios
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari260
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari2601
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari260_ios
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari270
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_safari270_ios
-- Installing: /Users/runner/work/APIClient/APIClient/engine/.work/curl-impersonate-work-d79ee24e967f673910871e9c5e88f39b.2760/install/bin/curl_tor145
[curl-impersonate] d79ee24e967f673910871e9c5e88f39b -> /Users/runner/work/APIClient/APIClient/engine/.work/obj/.pins-2760@pid/curl-impersonate-d79ee24e967f673910871e9c5e88f39b
{"include":"/Users/runner/work/APIClient/APIClient/engine/.work/obj/.pins-2760@pid/curl-impersonate-d79ee24e967f673910871e9c5e88f39b/include","lib":"/Users/runner/work/APIClient/APIClient/engine/.work/obj/.pins-2760@pid/curl-impersonate-d79ee24e967f673910871e9c5e88f39b/lib/libcurl-impersonate.a","libs":["-L/Users/runner/work/APIClient/APIClient/engine/.work/obj/.pins-2760@pid/curl-impersonate-d79ee24e967f673910871e9c5e88f39b/lib/deps","-framework","Security","-framework","CoreFoundation","-framework","CoreServices","-lcares","-lresolv","-lssl","-lcrypto","-lc++","-lz","-lbrotlidec","-lbrotlicommon","-lzstd","-lnghttp2","-lngtcp2","-lngtcp2_crypto_boringssl","-lnghttp3","-licucore","-liconv"]}
```

## build
command: cargo build --locked --release -p apiclient-host -p apiclient-net-process
exit: 0
seconds: 263
```
   Compiling rustix v1.1.6
   Compiling bitflags v1.3.2
   Compiling pin-project-lite v0.2.18
   Compiling zmij v1.0.23
   Compiling sponge-cursor v0.1.0
   Compiling mach2 v0.6.0
   Compiling tracing-core v0.1.36
   Compiling foreign-types-shared v0.3.1
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling foreign-types v0.5.0
   Compiling tracing v0.1.44
   Compiling cranelift-native v0.138.0
   Compiling core-graphics-types v0.1.3
   Compiling objc2-foundation v0.2.2
   Compiling winit v0.30.12
   Compiling idna_adapter v1.2.2
   Compiling cranelift-frontend v0.138.0
   Compiling wasmtime v51.0.0
   Compiling itertools v0.14.0
   Compiling polyval v0.7.3
   Compiling objc2-foundation v0.3.2
   Compiling aead v0.6.1
   Compiling errno v0.3.15
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling percent-encoding v2.3.2
   Compiling getrandom v0.4.3
   Compiling subtle v2.6.1
   Compiling public_suffix v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling raw-window-handle v0.6.2
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling serde_json v1.0.154
   Compiling ref-cast v1.0.27
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
   Compiling form_urlencoded v1.2.3
   Compiling objc2-quartz-core v0.3.2
   Compiling ghash v0.6.0
   Compiling idna v1.1.0
   Compiling rayon v1.12.0
   Compiling module-lattice v0.2.4
   Compiling objc2-app-kit v0.2.2
   Compiling core-graphics v0.23.2
   Compiling sha3 v0.12.0
   Compiling shake v0.1.0
   Compiling aes v0.9.4
   Compiling objc2-core-graphics v0.3.2
   Compiling poly1305 v0.9.1
   Compiling ctr v0.10.1
   Compiling chacha20 v0.10.2
   Compiling hmac v0.13.0
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling async-trait v0.1.92
   Compiling ref-cast-impl v1.0.27
   Compiling kem v0.3.0
   Compiling itoa v1.0.19
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling smol_str v0.2.2
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling dpi v0.1.2
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling cursor-icon v1.2.0
   Compiling once_cell v1.21.4
   Compiling ml-kem v0.3.4
   Compiling hkdf v0.13.0
   Compiling chacha20poly1305 v0.11.0
   Compiling aes-gcm v0.11.1
   Compiling softbuffer v0.4.8
   Compiling url v2.5.8
   Compiling x25519-dalek v3.0.0
   Compiling sha2 v0.11.3
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
   Compiling base64 v0.22.1
   Compiling base64 v0.23.1
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
   Compiling sfv v0.16.1
   Compiling apiclient-net-stack v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_stack)
    Finished `release` profile [optimized + debuginfo] target(s) in 4m 23s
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
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-host apiclient-host cb5776908a7cd0a7cbccc77d2439691dbe5fbf9a1a35d4a4cf6f1b6151dd2563
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-net-process apiclient-net-process cb5776908a7cd0a7cbccc77d2439691dbe5fbf9a1a35d4a4cf6f1b6151dd2563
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
@PROCESS {"role":"engine","zone_pid":51403,"pids":[51405]}
@ENDED {"role":"engine","zone_pid":51403,"pids":[51405],"exit":"code","status":0}
sandbox selftest: the engine role started, sealed and ended Code(0)
```

red steps: 0
