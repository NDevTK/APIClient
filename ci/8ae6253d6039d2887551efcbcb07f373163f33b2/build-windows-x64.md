# MINGW64_NT-10.0-26100 host build
runner: Windows X64 (win25-vs2026 20261129.326.1)
revision: 8ae6253d6039d2887551efcbcb07f373163f33b2
run: https://github.com/NDevTK/APIClient/actions/runs/47589408701 attempt 1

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
seconds: 142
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
-- Configuring done (98.9s)
-- Generating done (0.1s)
CMake Warning (unused-cli):
  Manually-specified variables were not used by the project:

    CMAKE_CXX_COMPILER


-- Build files have been written to: C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044/build/deps/build/cares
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
2956--- Build files have been written to: C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044/build/deps/build/boringssl
2957-[46/73] Performing build step for 'boringssl'
2958:FAILED: [code=1] boringssl-prefix/src/boringssl-stamp/boringssl-build C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044/build/boringssl-prefix/src/boringssl-stamp/boringssl-build 
2959-C:\Windows\system32\cmd.exe /C "cd /D C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\build\boringssl && "C:\Program Files\CMake\bin\cmake.exe" --build C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044/build/deps/build/boringssl --config Release --target ssl crypto --parallel 4 && "C:\Program Files\CMake\bin\cmake.exe" -E touch C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044/build/boringssl-prefix/src/boringssl-stamp/boringssl-build"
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
2970-[11/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\p256_beeu-x86_64-asm-win.asm.obj
2971-[12/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\ghash-x86_64-win.asm.obj
2972-[13/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\rdrand-x86_64-win.asm.obj
2973-[14/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\rsaz-avx2-win.asm.obj
2974-[15/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha1-586-win.asm.obj
2975-[16/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\p256-x86_64-asm-win.asm.obj
2976-[17/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha256-586-win.asm.obj
2977-[18/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha512-586-win.asm.obj
2978-[19/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha256-x86_64-win.asm.obj
2979-[20/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\vpaes-x86-win.asm.obj
2980-[21/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha1-x86_64-win.asm.obj
2981-[22/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha512-x86_64-win.asm.obj
2982-[23/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\vpaes-x86_64-win.asm.obj
2983-[24/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\x86-mont-win.asm.obj
2984-[25/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\x86_64-mont-win.asm.obj
2985-[26/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\x86_64-mont5-win.asm.obj
2986-[27/316] Building CXX object CMakeFiles\crypto.dir\crypto\aes\aes.cc.obj
2987:FAILED: [code=1] CMakeFiles/crypto.dir/crypto/aes/aes.cc.obj 
2988-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\crypto.dir\crypto\aes\aes.cc.obj -clang:-MFCMakeFiles\crypto.dir\crypto\aes\aes.cc.obj.d /FoCMakeFiles\crypto.dir\crypto\aes\aes.cc.obj /FdCMakeFiles\crypto.dir\crypto.pdb -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\crypto\aes\aes.cc
2989-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\crypto\aes\aes.cc:17:
2990-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include\openssl/aes.h:18:
2991-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include\openssl/base.h:404:
2992-In file included from C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\memory:8:
2993-In file included from C:\Program Files\LLVM\lib\clang\20\include\yvals_core.h:17:
2994-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(923,1): error: static assertion failed: error STL1000: Unexpected compiler version, expected Clang 22 or newer.
2995-  923 | _EMIT_STL_ERROR(STL1000, "Unexpected compiler version, expected Clang 22 or newer.");
2996-      | ^~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
2997-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(537,58): note: expanded from macro '_EMIT_STL_ERROR'
2998-  537 | #define _EMIT_STL_ERROR(NUMBER, MESSAGE)   static_assert(false, "error " #NUMBER ": " MESSAGE)
2999-      |                                                          ^~~~~
3000-1 error generated.
3001-[28/316] Building CXX object CMakeFiles\crypto.dir\crypto\asn1\a_bool.cc.obj
3002:FAILED: [code=1] CMakeFiles/crypto.dir/crypto/asn1/a_bool.cc.obj 
3003-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\crypto.dir\crypto\asn1\a_bool.cc.obj -clang:-MFCMakeFiles\crypto.dir\crypto\asn1\a_bool.cc.obj.d /FoCMakeFiles\crypto.dir\crypto\asn1\a_bool.cc.obj /FdCMakeFiles\crypto.dir\crypto.pdb -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\crypto\asn1\a_bool.cc
3004-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\crypto\asn1\a_bool.cc:15:
3005-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include\openssl/asn1.h:18:
3006-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include\openssl/base.h:404:
3007-In file included from C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\memory:8:
3008-In file included from C:\Program Files\LLVM\lib\clang\20\include\yvals_core.h:17:
3009-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(923,1): error: static assertion failed: error STL1000: Unexpected compiler version, expected Clang 22 or newer.
3010-  923 | _EMIT_STL_ERROR(STL1000, "Unexpected compiler version, expected Clang 22 or newer.");
3011-      | ^~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
3012-C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\include\yvals_core.h(537,58): note: expanded from macro '_EMIT_STL_ERROR'
3013-  537 | #define _EMIT_STL_ERROR(NUMBER, MESSAGE)   static_assert(false, "error " #NUMBER ": " MESSAGE)
3014-      |                                                          ^~~~~
3015-1 error generated.
3016-[29/316] Building CXX object CMakeFiles\crypto.dir\crypto\asn1\a_bitstr.cc.obj
3017:FAILED: [code=1] CMakeFiles/crypto.dir/crypto/asn1/a_bitstr.cc.obj 
3018-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\crypto.dir\crypto\asn1\a_bitstr.cc.obj -clang:-MFCMakeFiles\crypto.dir\crypto\asn1\a_bitstr.cc.obj.d /FoCMakeFiles\crypto.dir\crypto\asn1\a_bitstr.cc.obj /FdCMakeFiles\crypto.dir\crypto.pdb -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\crypto\asn1\a_bitstr.cc
3019-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\crypto\asn1\a_bitstr.cc:15:
3020-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include\openssl/asn1.h:18:
3021-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include\openssl/base.h:404:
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
3033-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\fipsmodule.dir\crypto\fipsmodule\bcm.cc.obj -clang:-MFCMakeFiles\fipsmodule.dir\crypto\fipsmodule\bcm.cc.obj.d /FoCMakeFiles\fipsmodule.dir\crypto\fipsmodule\bcm.cc.obj /FdCMakeFiles\fipsmodule.dir\ -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\crypto\fipsmodule\bcm.cc
3034-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\crypto\fipsmodule\bcm.cc:19:
3035-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include\openssl/crypto.h:18:
3036-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.9044\build\deps\src\boringssl\include\openssl/base.h:404:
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

## build
command: cargo build --locked --release -p apiclient-host -p apiclient-net-process
exit: 101
seconds: 287
```
   Compiling windows_x86_64_msvc v0.52.6
   Compiling leb128fmt v0.1.0
   Compiling wasm-encoder v0.263.0
   Compiling wasmprinter v0.263.0
   Compiling object v0.40.0
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling rayon-core v1.13.0
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling find-msvc-tools v0.1.16
   Compiling either v1.19.0
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling shlex v2.0.1
   Compiling cc v1.12.0
   Compiling wasmtime-environ v51.0.0
   Compiling icu_properties v2.4.0
   Compiling icu_normalizer v2.4.0
   Compiling zmij v1.0.23
   Compiling pin-project-lite v0.2.18
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling cfg_aliases v0.2.2
   Compiling libc v0.2.191
   Compiling tracing-core v0.1.36
   Compiling tracing v0.1.44
   Compiling winit v0.30.12
   Compiling windows-targets v0.52.6
   Compiling idna_adapter v1.2.2
   Compiling wasmtime v51.0.0
   Compiling itertools v0.14.0
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
   Compiling raw-window-handle v0.6.2
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling serde_json v1.0.154
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling percent-encoding v2.3.2
   Compiling ref-cast v1.0.27
   Compiling form_urlencoded v1.2.3
   Compiling idna v1.1.0
   Compiling rayon v1.12.0
   Compiling windows-sys v0.52.0
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling async-trait v0.1.92
   Compiling ref-cast-impl v1.0.27
   Compiling cursor-icon v1.2.0
   Compiling smol_str v0.2.2
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling itoa v1.0.19
   Compiling once_cell v1.21.4
   Compiling unicode-segmentation v1.13.3
   Compiling dpi v0.1.2
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling url v2.5.8
   Compiling softbuffer v0.4.8
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
   Compiling base64 v0.22.1
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
   Compiling base64 v0.23.1
   Compiling sfv v0.16.1
error: failed to run custom build command for `apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)`

Caused by:
  process didn't exit successfully: `D:\a\APIClient\APIClient\host\target\release\build\apiclient-net-process-da5845f30a901a4a\build-script-build` (exit code: 101)
  --- stdout
  cargo::rerun-if-env-changed=APICLIENT_REVISION
  cargo::rustc-env=APICLIENT_REVISION=0c2eeb8ff4abb5237b6007f9f679e3e77088eff5aae7751bb0ebe0e9e0cf81ed
  cargo::rerun-if-env-changed=APICLIENT_CURL_INCLUDE

  --- stderr

  thread 'main' (7916) panicked at net_process\build.rs:90:9:
  APICLIENT_CURL_INCLUDE is unset: build host/net through testing/wire_native.mjs or engine/native_host.mjs, which name the stack engine/curl_impersonate.mjs builds
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
304-   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
305-   Compiling base64 v0.23.1
306-   Compiling sfv v0.16.1
307:error: failed to run custom build command for `apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)`
308-
309-Caused by:
310-  process didn't exit successfully: `D:\a\APIClient\APIClient\host\target\release\build\apiclient-net-process-da5845f30a901a4a\build-script-build` (exit code: 101)
311-  --- stdout
312-  cargo::rerun-if-env-changed=APICLIENT_REVISION
313-  cargo::rustc-env=APICLIENT_REVISION=0c2eeb8ff4abb5237b6007f9f679e3e77088eff5aae7751bb0ebe0e9e0cf81ed
314-  cargo::rerun-if-env-changed=APICLIENT_CURL_INCLUDE
315-
316-  --- stderr
317-
318:  thread 'main' (7916) panicked at net_process\build.rs:90:9:
319-  APICLIENT_CURL_INCLUDE is unset: build host/net through testing/wire_native.mjs or engine/native_host.mjs, which name the stack engine/curl_impersonate.mjs builds
320-  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
321-warning: build failed, waiting for other jobs to finish...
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
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-host.exe apiclient-host 0c2eeb8ff4abb5237b6007f9f679e3e77088eff5aae7751bb0ebe0e9e0cf81ed
exit: 1
seconds: 0
```
-: line 1: D:\a\_temp/built/apiclient-host.exe: No such file or directory
```
reasons:
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-net-process.exe apiclient-net-process 0c2eeb8ff4abb5237b6007f9f679e3e77088eff5aae7751bb0ebe0e9e0cf81ed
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
seconds: 0
```
../testing/ci/report.sh: line 24: D:\a\_temp/built/apiclient-host.exe: No such file or directory
```
reasons:
```
```

red steps: 6
