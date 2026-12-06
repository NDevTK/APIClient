# host matrix
runner: Windows X64 (win25-vs2026 20261129.326.1)
revision: 1131b2f461813d4ef45dd4b04c6a1ad69f401f0a
run: https://github.com/NDevTK/APIClient/actions/runs/47589181837 attempt 1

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
seconds: 135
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
-- Configuring done (89.5s)
-- Generating done (0.1s)
CMake Warning (unused-cli):
  Manually-specified variables were not used by the project:

    CMAKE_CXX_COMPILER


-- Build files have been written to: C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132/build/deps/build/cares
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
2956--- Build files have been written to: C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132/build/deps/build/boringssl
2957-[46/73] Performing build step for 'boringssl'
2958:FAILED: [code=1] boringssl-prefix/src/boringssl-stamp/boringssl-build C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132/build/boringssl-prefix/src/boringssl-stamp/boringssl-build 
2959-C:\Windows\system32\cmd.exe /C "cd /D C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\build\boringssl && "C:\Program Files\CMake\bin\cmake.exe" --build C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132/build/deps/build/boringssl --config Release --target ssl crypto --parallel 4 && "C:\Program Files\CMake\bin\cmake.exe" -E touch C:/o/curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132/build/boringssl-prefix/src/boringssl-stamp/boringssl-build"
2960-[1/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\aes-gcm-avx2-x86_64-win.asm.obj
2961-[2/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\aes-gcm-avx512-x86_64-win.asm.obj
2962-[3/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\aesni-gcm-x86_64-win.asm.obj
2963-[4/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\aesni-x86-win.asm.obj
2964-[5/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\bn-586-win.asm.obj
2965-[6/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\co-586-win.asm.obj
2966-[7/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\ghash-ssse3-x86-win.asm.obj
2967-[8/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\aesni-x86_64-win.asm.obj
2968-[9/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\ghash-ssse3-x86_64-win.asm.obj
2969-[10/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\ghash-x86-win.asm.obj
2970-[11/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\ghash-x86_64-win.asm.obj
2971-[12/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\p256_beeu-x86_64-asm-win.asm.obj
2972-[13/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\rdrand-x86_64-win.asm.obj
2973-[14/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha1-586-win.asm.obj
2974-[15/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\rsaz-avx2-win.asm.obj
2975-[16/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\p256-x86_64-asm-win.asm.obj
2976-[17/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha256-586-win.asm.obj
2977-[18/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha512-586-win.asm.obj
2978-[19/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha256-x86_64-win.asm.obj
2979-[20/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha1-x86_64-win.asm.obj
2980-[21/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\sha512-x86_64-win.asm.obj
2981-[22/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\vpaes-x86-win.asm.obj
2982-[23/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\x86-mont-win.asm.obj
2983-[24/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\vpaes-x86_64-win.asm.obj
2984-[25/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\x86_64-mont-win.asm.obj
2985-[26/316] Building ASM_NASM object CMakeFiles\fipsmodule.dir\gen\bcm\x86_64-mont5-win.asm.obj
2986-[27/316] Building CXX object CMakeFiles\crypto.dir\crypto\aes\aes.cc.obj
2987:FAILED: [code=1] CMakeFiles/crypto.dir/crypto/aes/aes.cc.obj 
2988-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\crypto.dir\crypto\aes\aes.cc.obj -clang:-MFCMakeFiles\crypto.dir\crypto\aes\aes.cc.obj.d /FoCMakeFiles\crypto.dir\crypto\aes\aes.cc.obj /FdCMakeFiles\crypto.dir\crypto.pdb -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\crypto\aes\aes.cc
2989-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\crypto\aes\aes.cc:17:
2990-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include\openssl/aes.h:18:
2991-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include\openssl/base.h:404:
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
3003-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\crypto.dir\crypto\asn1\a_bitstr.cc.obj -clang:-MFCMakeFiles\crypto.dir\crypto\asn1\a_bitstr.cc.obj.d /FoCMakeFiles\crypto.dir\crypto\asn1\a_bitstr.cc.obj /FdCMakeFiles\crypto.dir\crypto.pdb -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\crypto\asn1\a_bitstr.cc
3004-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\crypto\asn1\a_bitstr.cc:15:
3005-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include\openssl/asn1.h:18:
3006-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include\openssl/base.h:404:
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
3018-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\crypto.dir\crypto\asn1\a_bool.cc.obj -clang:-MFCMakeFiles\crypto.dir\crypto\asn1\a_bool.cc.obj.d /FoCMakeFiles\crypto.dir\crypto\asn1\a_bool.cc.obj /FdCMakeFiles\crypto.dir\crypto.pdb -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\crypto\asn1\a_bool.cc
3019-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\crypto\asn1\a_bool.cc:15:
3020-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include\openssl/asn1.h:18:
3021-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include\openssl/base.h:404:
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
3033-"C:\Program Files\LLVM\bin\clang-cl.exe"  /nologo -TP -DBORINGSSL_IMPLEMENTATION -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_HAS_EXCEPTIONS=0 -IC:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include /DWIN32 /D_WINDOWS /EHsc -Wno-macro-redefined -fno-strict-aliasing /O2 /Ob2 /DNDEBUG -std:c++17 -MT -Werror -Wformat=2 -Wmissing-field-initializers -Wshadow -Wsign-compare -Wtype-limits -Wvla -Wwrite-strings -Wimplicit-fallthrough -W3 -Wno-unused-parameter -Wno-deprecated -Wnewline-eof -Wextra-semi -fcolor-diagnostics -Wheader-hygiene -Wmissing-prototypes -Wstring-concatenation -Wframe-larger-than=25344 -Wctad-maybe-unsupported -clang:-MD -clang:-MTCMakeFiles\fipsmodule.dir\crypto\fipsmodule\bcm.cc.obj -clang:-MFCMakeFiles\fipsmodule.dir\crypto\fipsmodule\bcm.cc.obj.d /FoCMakeFiles\fipsmodule.dir\crypto\fipsmodule\bcm.cc.obj /FdCMakeFiles\fipsmodule.dir\ -c -- C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\crypto\fipsmodule\bcm.cc
3034-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\crypto\fipsmodule\bcm.cc:19:
3035-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include\openssl/crypto.h:18:
3036-In file included from C:\o\curl-impersonate-work-397d9cffa53343839413c6fb2016b61e.6132\build\deps\src\boringssl\include\openssl/base.h:404:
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

