# MINGW64_NT-10.0-26100 host build
runner: Windows X64 (win25-vs2026 20261129.326.1)
revision: 6bcf242e622b7b2651898b4102f49bbe79644aee
run: https://github.com/NDevTK/APIClient/actions/runs/47584418534 attempt 1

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
seconds: 7
```
[curl-impersonate] building e89304c4cc41c42af34cad74d48c6791 from 050900aaeb01946c27362033f9b65033a7e03499 in C:\o\curl-impersonate-work-e89304c4cc41c42af34cad74d48c6791.6412
[curl-impersonate] ZLIB      sha256 02dd159783677a749c04adbdd02b55b8a2bcc7e054f51b76b549199a916ad584  https://github.com/madler/zlib/releases/download/v1.4/zlib-1.4.tar.gz
[curl-impersonate] ZSTD      sha256 2ba599ae2a257976278e7e71e998433a387bfd18aa7b78678229fd5d84f5e9b8  https://github.com/facebook/zstd/releases/download/v1.6.0/zstd-1.6.0.tar.gz
file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:174
    if (got !== want) throw new Error("[curl-impersonate] " + stem + " from " + url + " hashes " + got + ", pinned " + want);
                            ^

Error: [curl-impersonate] BROTLI from https://github.com/google/brotli/archive/refs/tags/v1.2.1.tar.gz hashes 93e2ba498ce34cdd8fd01f4497ddd7a531fec567d4664e0bf8983105bb97253e, pinned 98d35d11a78dc453aebb7d10c3748f3f73ff78c8267c0dc697b8631f67bf7e8f
    at curlImpersonate (file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:174:29)
    at file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:220:13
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
seconds: 10
```
  Downloaded cursor-icon v1.2.0
  Downloaded embedded-io v0.4.0
  Downloaded winit v0.30.12
  Downloaded raw-window-handle v0.6.2
  Downloaded pulley-interpreter v51.0.0
  Downloaded rustc-hash v2.1.3
  Downloaded cpufeatures v0.2.17
  Downloaded wasmtime v51.0.0
  Downloaded generic-array v0.14.7
  Downloaded itoa v1.0.19
  Downloaded rayon v1.12.0
  Downloaded icu_locale_core v2.4.0
  Downloaded cranelift-codegen v0.138.0
  Downloaded base64 v0.22.1
  Downloaded rayon-core v1.13.0
  Downloaded serde_core v1.0.229
  Downloaded serde_derive v1.0.229
  Downloaded libm v0.2.16
  Downloaded crc32fast v1.5.6
  Downloaded icu_properties_data v2.4.0
  Downloaded ref-cast-impl v1.0.27
  Downloaded rustc-demangle v0.1.28
  Downloaded litemap v0.8.3
  Downloaded windows-sys v0.61.2
  Downloaded hashbrown v0.17.2
  Downloaded cranelift-assembler-x64 v0.138.0
  Downloaded crossbeam-deque v0.8.8
  Downloaded cranelift-codegen-meta v0.138.0
  Downloaded windows-sys v0.52.0
  Downloaded cobs v0.3.0
  Downloaded regalloc2 v0.15.3
  Downloaded icu_normalizer v2.4.0
   Compiling proc-macro2 v1.0.107
   Compiling quote v1.0.47
   Compiling unicode-ident v1.0.27
   Compiling serde_core v1.0.229
   Compiling serde v1.0.229
error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\quote-487e3c3ee9f1a082\\rustccRKKRC\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.build_script_build.5eaa11955ee9debf-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

note: `link.exe` returned an unexpected error

note: the Visual Studio build tools may need to be repaired using the Visual Studio installer

note: or a necessary component may be missing from the "C++ build tools" workload

error: could not compile `quote` (build script) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde_core-2c8b1103f51f0736\\rustcGN5VnI\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.build_script_build.a6c9e685e392e0f2-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\proc-macro2-0edb6465bfccd072\\rustcTzTmS8\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.build_script_build.90447a18d9faffc4-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

error: could not compile `serde_core` (build script) due to 1 previous error
error: could not compile `proc-macro2` (build script) due to 1 previous error
error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde-d99846279d202d0d\\rustcvYejm9\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.build_script_build.122370eb11f5e4c5-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

error: could not compile `serde` (build script) due to 1 previous error
```
reasons:
```
159-   Compiling unicode-ident v1.0.27
160-   Compiling serde_core v1.0.229
161-   Compiling serde v1.0.229
162:error: linking with `link.exe` failed: exit code: 1
163-  |
164-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\quote-487e3c3ee9f1a082\\rustccRKKRC\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
165-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
166-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.build_script_build.5eaa11955ee9debf-cgu.0.rcgu.o'
167-          Try '/usr/bin/link --help' for more information.
168-          
169-
170-note: `link.exe` returned an unexpected error
171-
172-note: the Visual Studio build tools may need to be repaired using the Visual Studio installer
173-
174-note: or a necessary component may be missing from the "C++ build tools" workload
175-
176:error: could not compile `quote` (build script) due to 1 previous error
177-warning: build failed, waiting for other jobs to finish...
178:error: linking with `link.exe` failed: exit code: 1
179-  |
180-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde_core-2c8b1103f51f0736\\rustcGN5VnI\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
181-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
182-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.build_script_build.a6c9e685e392e0f2-cgu.0.rcgu.o'
183-          Try '/usr/bin/link --help' for more information.
184-          
185-
186:error: linking with `link.exe` failed: exit code: 1
187-  |
188-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\proc-macro2-0edb6465bfccd072\\rustcTzTmS8\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
189-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
190-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.build_script_build.90447a18d9faffc4-cgu.0.rcgu.o'
191-          Try '/usr/bin/link --help' for more information.
192-          
193-
194:error: could not compile `serde_core` (build script) due to 1 previous error
195:error: could not compile `proc-macro2` (build script) due to 1 previous error
196:error: linking with `link.exe` failed: exit code: 1
197-  |
198-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde-d99846279d202d0d\\rustcvYejm9\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
199-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
200-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\release\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.build_script_build.122370eb11f5e4c5-cgu.0.rcgu.o'
201-          Try '/usr/bin/link --help' for more information.
202-          
203-
204:error: could not compile `serde` (build script) due to 1 previous error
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
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-host.exe apiclient-host 898b7d14fbf3b23d334bc098c44a96c01d9d10cfc10c8996c32ff07e61072956
exit: 1
seconds: 0
```
-: line 1: D:\a\_temp/built/apiclient-host.exe: No such file or directory
```
reasons:
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - D:\a\_temp/built/apiclient-net-process.exe apiclient-net-process 898b7d14fbf3b23d334bc098c44a96c01d9d10cfc10c8996c32ff07e61072956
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
