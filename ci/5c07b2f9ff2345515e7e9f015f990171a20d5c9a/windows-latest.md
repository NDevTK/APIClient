# host matrix
runner: Windows X64 (win25-vs2026 20261129.326.1)
revision: 5c07b2f9ff2345515e7e9f015f990171a20d5c9a
run: https://github.com/NDevTK/APIClient/actions/runs/47588278467 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 0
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
seconds: 155
```
-- Looking for RegisterWaitForSingleObject
-- Looking for RegisterWaitForSingleObject - found
-- Looking for inet_net_pton
-- Looking for inet_net_pton - not found
-- Looking for ioctl
-- Looking for ioctl - not found
-- Looking for ioctlsocket
-- Looking for ioctlsocket - found
-- Looking for IoctlSocket
-- Looking for IoctlSocket - not found
-- Looking for recv
-- Looking for recv - found
-- Looking for recvfrom
-- Looking for recvfrom - found
-- Looking for send
-- Looking for send - found
-- Looking for sendto
-- Looking for sendto - found
-- Looking for setsockopt
-- Looking for setsockopt - found
-- Looking for socket
-- Looking for socket - found
-- Looking for strcasecmp
-- Looking for strcasecmp - not found
-- Looking for strcmpi
-- Looking for strcmpi - found
-- Looking for strdup
-- Looking for strdup - found
-- Looking for stricmp
-- Looking for stricmp - found
-- Looking for strncasecmp
-- Looking for strncasecmp - not found
-- Looking for strncmpi
-- Looking for strncmpi - not found
-- Looking for strnicmp
-- Looking for strnicmp - found
-- Looking for writev
-- Looking for writev - not found
-- Looking for arc4random_buf
-- Looking for arc4random_buf - not found
-- Looking for stat
-- Looking for stat - found
-- Looking for getifaddrs
-- Looking for getifaddrs - not found
-- Looking for poll
-- Looking for poll - not found
-- Looking for pipe
-- Looking for pipe - not found
-- Looking for pipe2
-- Looking for pipe2 - not found
-- Looking for kqueue
-- Looking for kqueue - not found
-- Looking for epoll_create1
-- Looking for epoll_create1 - not found
-- Looking for __system_property_get
-- Looking for __system_property_get - not found
-- Configuring done (111.4s)
-- Generating done (0.1s)
CMake Warning (unused-cli):
  Manually-specified variables were not used by the project:

    CMAKE_CXX_COMPILER


-- Build files have been written to: C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416/build/deps/build/cares
ninja: build stopped: subcommand failed.
file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:36
    throw new Error("[curl-impersonate] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") +
          ^

Error: [curl-impersonate] cmake --build failed (rc=1)

    at must (file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:36:11)
    at curlImpersonate (file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:226:3)
    at file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:254:13
    at ModuleJob.run (node:internal/modules/esm/module_job:343:25)
    at async onImport.tracePromise.__proto__ (node:internal/modules/esm/loader:681:26)
    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:117:5)

Node.js v22.23.5
```
reasons:
```
2955-
2956--- Build files have been written to: C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416/build/deps/build/boringssl
2957-[46/73] Performing build step for 'boringssl'
2958:FAILED: [code=1] boringssl-prefix/src/boringssl-stamp/boringssl-build C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416/build/boringssl-prefix/src/boringssl-stamp/boringssl-build 
2959-C:\Windows\system32\cmd.exe /C "cd /D C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\build\boringssl && "C:\Program Files\CMake\bin\cmake.exe" --build C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416/build/deps/build/boringssl --config Release --target ssl crypto --parallel 4 && "C:\Program Files\CMake\bin\cmake.exe" -E touch C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416/build/boringssl-prefix/src/boringssl-stamp/boringssl-build"
2960-[1/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\aes-gcm-avx512-x86_64-win.asm.obj
2961-[2/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\aes-gcm-avx2-x86_64-win.asm.obj
2962-[3/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\aesni-gcm-x86_64-win.asm.obj
2963-[4/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\aesni-x86-win.asm.obj
2964-[5/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\aesni-x86_64-win.asm.obj
2965-[6/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\bn-586-win.asm.obj
2966-[7/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\ghash-ssse3-x86-win.asm.obj
2967-[8/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\co-586-win.asm.obj
2968-[9/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\ghash-x86-win.asm.obj
2969-[10/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\ghash-ssse3-x86_64-win.asm.obj
2970-[11/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\ghash-x86_64-win.asm.obj
2971-[12/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\p256_beeu-x86_64-asm-win.asm.obj
2972-[13/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\rdrand-x86_64-win.asm.obj
2973-[14/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\rsaz-avx2-win.asm.obj
2974-[15/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha1-586-win.asm.obj
2975-[16/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\p256-x86_64-asm-win.asm.obj
2976-[17/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha256-586-win.asm.obj
2977-[18/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha512-586-win.asm.obj
2978-[19/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha256-x86_64-win.asm.obj
2979-[20/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\vpaes-x86-win.asm.obj
2980-[21/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha1-x86_64-win.asm.obj
2981-[22/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\x86-mont-win.asm.obj
2982-[23/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\vpaes-x86_64-win.asm.obj
2983-[24/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha512-x86_64-win.asm.obj
2984-[25/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\x86_64-mont-win.asm.obj
2985-[26/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\x86_64-mont5-win.asm.obj
2986-[27/316] Building CXX object CMakeFiles\crypto.dir\crypto\aes\aes.cc.obj
2987:FAILED: [code=1] CMakeFiles/crypto.dir/crypto/aes/aes.cc.obj 
2988-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\crypto.dir\crypto\aes\aes.cc.obj -clang:-MFCMakeFiles\crypto.dir\crypto\aes\aes.cc.obj.d /FoCMakeFiles\crypto.dir\crypto\aes\aes.cc.obj /FdCMakeFiles\crypto.dir\crypto.pdb -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\crypto\aes\aes.cc
2989-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\crypto\aes\aes.cc:17:
2990-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include\openssl/aes.h:18:
2991-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include\openssl/base.h:404:
2992-In file included from C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\memory:8:
2993-In file included from C:\Program Files\LLVM\lib\clang\20\include\yvals_core.h:17:
2994-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(923,1): error: static assertion failed: error STL1000: Unexpected compiler version, expected Clang 22 or newer.
2995-  923 | _EMIT_STL_ERROR(STL1000, "Unexpected compiler version, expected Clang 22 or newer.");
2996-      | ^~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
2997-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(537,58): note: expanded from macro '_EMIT_STL_ERROR'
2998-  537 | #define _EMIT_STL_ERROR(NUMBER, MESSAGE)   static_assert(false, "error " #NUMBER ": " MESSAGE)
2999-      |                                                          ^~~~~
3000-1 error generated.
3001-[28/316] Building CXX object CMakeFiles\crypto.dir\crypto\asn1\a_bitstr.cc.obj
3002:FAILED: [code=1] CMakeFiles/crypto.dir/crypto/asn1/a_bitstr.cc.obj 
3003-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\crypto.dir\crypto\asn1\a_bitstr.cc.obj -clang:-MFCMakeFiles\crypto.dir\crypto\asn1\a_bitstr.cc.obj.d /FoCMakeFiles\crypto.dir\crypto\asn1\a_bitstr.cc.obj /FdCMakeFiles\crypto.dir\crypto.pdb -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\crypto\asn1\a_bitstr.cc
3004-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\crypto\asn1\a_bitstr.cc:15:
3005-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include\openssl/asn1.h:18:
3006-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include\openssl/base.h:404:
3007-In file included from C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\memory:8:
3008-In file included from C:\Program Files\LLVM\lib\clang\20\include\yvals_core.h:17:
3009-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(923,1): error: static assertion failed: error STL1000: Unexpected compiler version, expected Clang 22 or newer.
3010-  923 | _EMIT_STL_ERROR(STL1000, "Unexpected compiler version, expected Clang 22 or newer.");
3011-      | ^~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
3012-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(537,58): note: expanded from macro '_EMIT_STL_ERROR'
3013-  537 | #define _EMIT_STL_ERROR(NUMBER, MESSAGE)   static_assert(false, "error " #NUMBER ": " MESSAGE)
3014-      |                                                          ^~~~~
3015-1 error generated.
3016-[29/316] Building CXX object CMakeFiles\crypto.dir\crypto\asn1\a_bool.cc.obj
3017:FAILED: [code=1] CMakeFiles/crypto.dir/crypto/asn1/a_bool.cc.obj 
3018-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\crypto.dir\crypto\asn1\a_bool.cc.obj -clang:-MFCMakeFiles\crypto.dir\crypto\asn1\a_bool.cc.obj.d /FoCMakeFiles\crypto.dir\crypto\asn1\a_bool.cc.obj /FdCMakeFiles\crypto.dir\crypto.pdb -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\crypto\asn1\a_bool.cc
3019-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\crypto\asn1\a_bool.cc:15:
3020-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include\openssl/asn1.h:18:
3021-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include\openssl/base.h:404:
3022-In file included from C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\memory:8:
3023-In file included from C:\Program Files\LLVM\lib\clang\20\include\yvals_core.h:17:
3024-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(923,1): error: static assertion failed: error STL1000: Unexpected compiler version, expected Clang 22 or newer.
3025-  923 | _EMIT_STL_ERROR(STL1000, "Unexpected compiler version, expected Clang 22 or newer.");
3026-      | ^~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
3027-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(537,58): note: expanded from macro '_EMIT_STL_ERROR'
3028-  537 | #define _EMIT_STL_ERROR(NUMBER, MESSAGE)   static_assert(false, "error " #NUMBER ": " MESSAGE)
3029-      |                                                          ^~~~~
3030-1 error generated.
3031-[30/316] Building CXX object CMakeFiles\fipsmodule.dir\crypto\fipsmodule\bcm.cc.obj
3032:FAILED: [code=1] CMakeFiles/fipsmodule.dir/crypto/fipsmodule/bcm.cc.obj 
3033-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\fipsmodule.dir\crypto\fipsmodule\bcm.cc.obj -clang:-MFCMakeFiles\fipsmodule.dir\crypto\fipsmodule\bcm.cc.obj.d /FoCMakeFiles\fipsmodule.dir\crypto\fipsmodule\bcm.cc.obj /FdCMakeFiles\fipsmodule.dir\ -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\crypto\fipsmodule\bcm.cc
3034-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\crypto\fipsmodule\bcm.cc:19:
3035-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include\openssl/crypto.h:18:
3036-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6416\build\deps\src\boringssl\include\openssl/base.h:404:
3037-In file included from C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\memory:8:
3038-In file included from C:\Program Files\LLVM\lib\clang\20\include\yvals_core.h:17:
3039-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(923,1): error: static assertion failed: error STL1000: Unexpected compiler version, expected Clang 22 or newer.
3040-  923 | _EMIT_STL_ERROR(STL1000, "Unexpected compiler version, expected Clang 22 or newer.");
3041-      | ^~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
3042-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(537,58): note: expanded from macro '_EMIT_STL_ERROR'
3043-  537 | #define _EMIT_STL_ERROR(NUMBER, MESSAGE)   static_assert(false, "error " #NUMBER ": " MESSAGE)
3044-      |                                                          ^~~~~
3045-1 error generated.
3046-ninja: build stopped: subcommand failed.
3047-[47/73] Performing configure step for 'nghttp2'
3048--- The C compiler identification is Clang 20.1.8 with MSVC-like command-line
3049--- Detecting C compiler ABI info
3050--- Detecting C compiler ABI info - done
3051--- Check for working C compiler: C:/Program Files/LLVM/bin/clang-cl.exe - skipped
3052--- Detecting C compile features
3053--- Detecting C compile features - done
3054--- Found Python3: C:/hostedtoolcache/windows/Python/3.15.2/x64/python3.exe (found version "3.15.2") found components: Interpreter
3055--- Found OpenSSL: optimized;C:/Program Files/OpenSSL/lib/VC/x64/MD/libcrypto.lib;debug;C:/Program Files/OpenSSL/lib/VC/x64/MDd/libcrypto.lib (found suitable version "3.6.5", minimum required is "1.1.1")
3056--- Could NOT find Libngtcp2 (missing: LIBNGTCP2_LIBRARY LIBNGTCP2_INCLUDE_DIR) (Required is at least version "1.0.0")
3057--- Could NOT find Libngtcp2_crypto_quictls (missing: LIBNGTCP2_CRYPTO_QUICTLS_LIBRARY LIBNGTCP2_CRYPTO_QUICTLS_INCLUDE_DIR) (Required is at least version "1.0.0")
```

## fmt
command: cargo fmt --check
exit: 0
seconds: 1
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --exclude apiclient-net-process --all-targets -- -D warnings
exit: 0
seconds: 136
```
    Checking postcard v1.2.0
   Compiling shlex v2.0.1
    Checking arbitrary v1.5.0
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling zmij v1.0.23
   Compiling libc v0.2.191
   Compiling find-msvc-tools v0.1.16
    Checking rustc-hash v2.1.3
    Checking regalloc2 v0.15.3
   Compiling cc v1.12.0
    Checking cranelift-control v0.138.0
    Checking tinystr v0.8.5
    Checking winapi-util v0.1.11
    Checking semver v1.0.28
    Checking utf_types v1.0.0
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
    Checking litemap v0.8.3
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
    Checking writeable v0.6.4
    Checking icu_locale_core v2.4.0
    Checking utf8_iter v1.1.0
    Checking wasmparser v0.263.0
   Compiling wasmtime v51.0.0
    Checking termcolor v1.4.1
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
   Compiling serde_json v1.0.154
   Compiling cfg_aliases v0.2.2
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
    Checking wasmprinter v0.263.0
   Compiling winit v0.30.12
    Checking object v0.40.0
    Checking icu_provider v2.4.0
    Checking icu_collections v2.4.0
   Compiling async-trait v0.1.92
    Checking wasmtime-internal-component-util v51.0.0
    Checking either v1.19.0
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Checking wasmtime-environ v51.0.0
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling ref-cast v1.0.27
    Checking icu_normalizer v2.4.0
    Checking icu_properties v2.4.0
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
    Checking pin-project-lite v0.2.18
    Checking tracing-core v0.1.36
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
    Checking tracing v0.1.44
    Checking windows-targets v0.52.6
    Checking rayon v1.12.0
    Checking idna_adapter v1.2.2
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking raw-window-handle v0.6.2
    Checking once_cell v1.21.4
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking idna v1.1.0
    Checking windows-sys v0.52.0
    Checking itoa v1.0.19
    Checking dpi v0.1.2
    Checking unicode-segmentation v1.13.3
    Checking smol_str v0.2.2
    Checking cursor-icon v1.2.0
    Checking url v2.5.8
    Checking softbuffer v0.4.8
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
    Checking base64 v0.22.1
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2m 14s
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 0
seconds: 555
```
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_check

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_compositor

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_engine

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_net

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_sandbox

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_view

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_window

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_zone

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests cookie_jar

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests fetch_metadata

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests http_cache

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests mime_sniff

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests public_suffix

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_check-bb44634b8cc36ea9.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_compositor-699b972bd1c8ab72.exe)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_engine-c6c73deb133cbe0b.exe)
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.21s
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-d30755d220dfc644.exe)
engine_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_host-bf924d51beb42ead.exe)
test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running tests\engine_role.rs (target\host-dev\deps\engine_role-1131b4b7056e992f.exe)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-d3916ecffc3ba62c.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-5c4d225c8b8a7000.exe)
net_process_ends: every row holds
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-7d7a545071f435ac.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-f3490d025f92f6c3.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-d2f230631294e787.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_zone-6f8a573a5cf57cec.exe)
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
     Running unittests src\lib.rs (target\host-dev\deps\cookie_jar-e93e2dba79c44bf6.exe)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\fetch_metadata-73c7b77d5425748f.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\http_cache-87cc355157a28cfb.exe)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\mime_sniff-296579ef3269a9fb.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\public_suffix-4398f1a53d595816.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 1
seconds: 12
```
   Compiling windows-sys v0.61.2
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 6.50s
     Running `target\host-dev\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
engine role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("5", Code(0))	0	holds
lockdown token: a file Users may read	("5", Code(0))	("5", Code(0))	REFUSED
win32k lockdown: user32.dll does not load	("1114", Code(0))	("1114", Code(0))	REFUSED
alternate desktop	("user32 load failed: A dynamic link library (DLL) initialization routine failed. (os error 1114)|user32 load failed: Not enough memory resources are available to process this command. (os error 8)", Code(0))	"Default"	REFUSED
AppContainer: a file granted to the network role's package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5 hosts=0", Code(0))	"ac=0 granted=0 ungranted=0 packages=0 hosts=0"	holds
low-privilege AppContainer: a file granted to every app package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5 hosts=0", Code(0))	"ac=0 granted=0 ungranted=0 packages=0 hosts=0"	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```
ran:
```
     Running `target\host-dev\examples\sandbox_probe.exe`
```
reasons:
```
13-AppContainer: a file granted to the network role's package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5 hosts=0", Code(0))	"ac=0 granted=0 ungranted=0 packages=0 hosts=0"	holds
14-low-privilege AppContainer: a file granted to every app package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5 hosts=0", Code(0))	"ac=0 granted=0 ungranted=0 packages=0 hosts=0"	holds
15-pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
16:error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```

red steps: 2
