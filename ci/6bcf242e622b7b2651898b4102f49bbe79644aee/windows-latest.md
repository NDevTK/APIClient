# host matrix
runner: Windows X64 (win25-vs2026 20261129.326.1)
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
host: x86_64-pc-windows-msvc
release: 1.97.0
LLVM version: 22.1.6
```

## curl-impersonate
command: node ../engine/curl_impersonate.mjs
exit: 1
seconds: 9
```
[curl-impersonate] building e89304c4cc41c42af34cad74d48c6791 from 050900aaeb01946c27362033f9b65033a7e03499 in C:\o\curl-impersonate-work-e89304c4cc41c42af34cad74d48c6791.4576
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

## fmt
command: cargo fmt --check
exit: 0
seconds: 2
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --exclude apiclient-net-process --all-targets -- -D warnings
exit: 101
seconds: 11
```
  Downloaded zerovec-derive v0.11.7
  Downloaded gimli v0.33.0
  Downloaded wasmtime-internal-fiber v51.0.0
  Downloaded thiserror-impl v2.0.21
  Downloaded object v0.40.0
  Downloaded smallvec v1.16.6
  Downloaded icu_normalizer v2.4.0
  Downloaded yoke v0.8.4
  Downloaded wasmtime-internal-core v51.0.0
  Downloaded libc v0.2.191
  Downloaded softbuffer v0.4.8
  Downloaded unicode-ident v1.0.27
  Downloaded wasmprinter v0.263.0
  Downloaded tracing-core v0.1.36
  Downloaded cranelift-codegen v0.138.0
  Downloaded wasm-encoder v0.263.0
  Downloaded zerotrie v0.2.5
  Downloaded url v2.5.8
  Downloaded typenum v1.20.1
  Downloaded unicode-segmentation v1.13.3
  Downloaded zerovec v0.11.9
  Downloaded serde_json v1.0.154
  Downloaded wasmparser v0.263.0
  Downloaded wasmtime-internal-cranelift v51.0.0
  Downloaded wasmtime-environ v51.0.0
  Downloaded syn v3.0.10
  Downloaded tracing v0.1.44
  Downloaded winit v0.30.12
  Downloaded windows_x86_64_msvc v0.52.6
  Downloaded wasmtime v51.0.0
  Downloaded windows-sys v0.52.0
  Downloaded windows-sys v0.61.2
   Compiling proc-macro2 v1.0.107
   Compiling unicode-ident v1.0.27
   Compiling quote v1.0.47
   Compiling serde_core v1.0.229
   Compiling serde v1.0.229
error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\rustc6KDqkW\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.build_script_build.5eaa11955ee9debf-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

note: `link.exe` returned an unexpected error

note: the Visual Studio build tools may need to be repaired using the Visual Studio installer

note: or a necessary component may be missing from the "C++ build tools" workload

error: could not compile `quote` (build script) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\rustcz5SvxE\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.build_script_build.a6c9e685e392e0f2-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\rustc3eWlxa\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.build_script_build.90447a18d9faffc4-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

error: could not compile `serde_core` (build script) due to 1 previous error
error: could not compile `proc-macro2` (build script) due to 1 previous error
error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\rustc1bQ5tK\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.build_script_build.122370eb11f5e4c5-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

error: could not compile `serde` (build script) due to 1 previous error
```
reasons:
```
159-   Compiling quote v1.0.47
160-   Compiling serde_core v1.0.229
161-   Compiling serde v1.0.229
162:error: linking with `link.exe` failed: exit code: 1
163-  |
164-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\rustc6KDqkW\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
165-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
166-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.build_script_build.5eaa11955ee9debf-cgu.0.rcgu.o'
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
180-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\rustcz5SvxE\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
181-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
182-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.build_script_build.a6c9e685e392e0f2-cgu.0.rcgu.o'
183-          Try '/usr/bin/link --help' for more information.
184-          
185-
186:error: linking with `link.exe` failed: exit code: 1
187-  |
188-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\rustc3eWlxa\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
189-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
190-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.build_script_build.90447a18d9faffc4-cgu.0.rcgu.o'
191-          Try '/usr/bin/link --help' for more information.
192-          
193-
194:error: could not compile `serde_core` (build script) due to 1 previous error
195:error: could not compile `proc-macro2` (build script) due to 1 previous error
196:error: linking with `link.exe` failed: exit code: 1
197-  |
198-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\rustc1bQ5tK\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
199-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
200-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.build_script_build.122370eb11f5e4c5-cgu.0.rcgu.o'
201-          Try '/usr/bin/link --help' for more information.
202-          
203-
204:error: could not compile `serde` (build script) due to 1 previous error
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 101
seconds: 0
```
   Compiling proc-macro2 v1.0.107
   Compiling quote v1.0.47
   Compiling serde_core v1.0.229
   Compiling serde v1.0.229
error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\rustcYvx9ls\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.build_script_build.5eaa11955ee9debf-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

note: `link.exe` returned an unexpected error

note: the Visual Studio build tools may need to be repaired using the Visual Studio installer

note: or a necessary component may be missing from the "C++ build tools" workload

error: could not compile `quote` (build script) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\rustchPgj60\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.build_script_build.122370eb11f5e4c5-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\rustcUHDcv6\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.build_script_build.a6c9e685e392e0f2-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

error: could not compile `serde` (build script) due to 1 previous error
error: could not compile `serde_core` (build script) due to 1 previous error
error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\rustchYqUlL\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.build_script_build.90447a18d9faffc4-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

error: could not compile `proc-macro2` (build script) due to 1 previous error
```
reasons:
```
2-   Compiling quote v1.0.47
3-   Compiling serde_core v1.0.229
4-   Compiling serde v1.0.229
5:error: linking with `link.exe` failed: exit code: 1
6-  |
7-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\rustcYvx9ls\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
8-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
9-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\quote-487e3c3ee9f1a082\\build_script_build-487e3c3ee9f1a082.build_script_build.5eaa11955ee9debf-cgu.0.rcgu.o'
10-          Try '/usr/bin/link --help' for more information.
11-          
12-
13-note: `link.exe` returned an unexpected error
14-
15-note: the Visual Studio build tools may need to be repaired using the Visual Studio installer
16-
17-note: or a necessary component may be missing from the "C++ build tools" workload
18-
19:error: could not compile `quote` (build script) due to 1 previous error
20-warning: build failed, waiting for other jobs to finish...
21:error: linking with `link.exe` failed: exit code: 1
22-  |
23-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\rustchPgj60\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
24-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
25-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde-d99846279d202d0d\\build_script_build-d99846279d202d0d.build_script_build.122370eb11f5e4c5-cgu.0.rcgu.o'
26-          Try '/usr/bin/link --help' for more information.
27-          
28-
29:error: linking with `link.exe` failed: exit code: 1
30-  |
31-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\rustcUHDcv6\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
32-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
33-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\serde_core-2c8b1103f51f0736\\build_script_build-2c8b1103f51f0736.build_script_build.a6c9e685e392e0f2-cgu.0.rcgu.o'
34-          Try '/usr/bin/link --help' for more information.
35-          
36-
37:error: could not compile `serde` (build script) due to 1 previous error
38:error: could not compile `serde_core` (build script) due to 1 previous error
39:error: linking with `link.exe` failed: exit code: 1
40-  |
41-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\rustchYqUlL\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
42-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
43-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\proc-macro2-0edb6465bfccd072\\build_script_build-0edb6465bfccd072.build_script_build.90447a18d9faffc4-cgu.0.rcgu.o'
44-          Try '/usr/bin/link --help' for more information.
45-          
46-
47:error: could not compile `proc-macro2` (build script) due to 1 previous error
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 101
seconds: 0
```
   Compiling version_check v0.9.5
   Compiling typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-sandbox-cd2635592ad643fc\\rustccuhCcu\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-sandbox-cd2635592ad643fc\\build_script_build_revision-cd2635592ad643fc.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-sandbox-cd2635592ad643fc\\build_script_build_revision-cd2635592ad643fc.build_script_build_revision.b310b3de3743abac-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

error: linking with `link.exe` failed: exit code: 1
  |
  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-check-10e69b27f39f486d\\rustccuhCcu\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-check-10e69b27f39f486d\\build_script_build_revision-10e69b27f39f486d.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
  = note: some arguments are omitted. use `--verbose` to show all linker arguments
  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-check-10e69b27f39f486d\\build_script_build_revision-10e69b27f39f486d.build_script_build_revision.a3c3243dd2f52805-cgu.0.rcgu.o'
          Try '/usr/bin/link --help' for more information.
          

note: `link.exe` returned an unexpected error

note: the Visual Studio build tools may need to be repaired using the Visual Studio installer

note: or a necessary component may be missing from the "C++ build tools" workload

error: could not compile `apiclient-check` (build script) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `apiclient-sandbox` (build script) due to 1 previous error
```
reasons:
```
2-   Compiling typenum v1.20.1
3-   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
4-   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
5:error: linking with `link.exe` failed: exit code: 1
6-  |
7-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-sandbox-cd2635592ad643fc\\rustccuhCcu\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-sandbox-cd2635592ad643fc\\build_script_build_revision-cd2635592ad643fc.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
8-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
9-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-sandbox-cd2635592ad643fc\\build_script_build_revision-cd2635592ad643fc.build_script_build_revision.b310b3de3743abac-cgu.0.rcgu.o'
10-          Try '/usr/bin/link --help' for more information.
11-          
12-
13:error: linking with `link.exe` failed: exit code: 1
14-  |
15-  = note: "C:\\Program Files\\Git\\usr\\bin\\link.exe" "/NOLOGO" "D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-check-10e69b27f39f486d\\rustccuhCcu\\symbols.o" "<2 object files omitted>" "<sysroot>\\lib\\rustlib\\x86_64-pc-windows-msvc\\lib/{libstd-*,libpanic_unwind-*,libcfg_if-*,libwindows_link-*,librustc_demangle-*,libstd_detect-*,libhashbrown-*,librustc_std_workspace_alloc-*,libunwind-*,librustc_std_workspace_core-*,liballoc-*,libcore-*,libcompiler_builtins-*}.rlib" "kernel32.lib" "kernel32.lib" "kernel32.lib" "ntdll.lib" "userenv.lib" "ws2_32.lib" "dbghelp.lib" "/defaultlib:libcmt" "/NXCOMPAT" "/OUT:D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-check-10e69b27f39f486d\\build_script_build_revision-10e69b27f39f486d.exe" "/OPT:REF,NOICF" "/DEBUG" "/PDBALTPATH:%_PDB%" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\intrinsic.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\liballoc.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libcore.natvis" "/NATVIS:<sysroot>\\lib\\rustlib\\etc\\libstd.natvis"
16-  = note: some arguments are omitted. use `--verbose` to show all linker arguments
17-  = note: /usr/bin/link: extra operand 'D:\\a\\APIClient\\APIClient\\host\\target\\host-dev\\build\\apiclient-check-10e69b27f39f486d\\build_script_build_revision-10e69b27f39f486d.build_script_build_revision.a3c3243dd2f52805-cgu.0.rcgu.o'
18-          Try '/usr/bin/link --help' for more information.
19-          
20-
21-note: `link.exe` returned an unexpected error
22-
23-note: the Visual Studio build tools may need to be repaired using the Visual Studio installer
24-
25-note: or a necessary component may be missing from the "C++ build tools" workload
26-
27:error: could not compile `apiclient-check` (build script) due to 1 previous error
28-warning: build failed, waiting for other jobs to finish...
29:error: could not compile `apiclient-sandbox` (build script) due to 1 previous error
```

red steps: 4
