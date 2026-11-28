# host matrix
runner: Windows X64 (win25-vs2026 20261123.321.1)
revision: 274efe0bc4685088e50c360239a580133f66d1e9
run: https://github.com/NDevTK/APIClient/actions/runs/46188245664 attempt 1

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

## fmt
command: cargo fmt --check
exit: 0
seconds: 1
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --exclude apiclient-net-process --all-targets -- -D warnings
exit: 101
seconds: 168
```
    Checking gimli v0.33.0
    Checking cranelift-bforest v0.138.0
    Checking digest v0.10.7
    Checking postcard v1.2.0
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
   Compiling shlex v2.0.1
    Checking rustc-hash v2.1.3
   Compiling find-msvc-tools v0.1.16
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking cpufeatures v0.2.17
    Checking arbitrary v1.5.0
    Checking sha2 v0.10.9
   Compiling cc v1.12.0
    Checking cranelift-control v0.138.0
    Checking regalloc2 v0.15.3
    Checking icu_provider v2.4.0
    Checking icu_collections v2.4.0
    Checking winapi-util v0.1.11
    Checking semver v1.0.28
    Checking bitflags v2.13.2
    Checking wasmparser v0.263.0
    Checking termcolor v1.4.1
   Compiling wasmtime v51.0.0
    Checking memchr v2.8.3
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
    Checking object v0.40.0
    Checking wasmprinter v0.263.0
    Checking icu_properties v2.4.0
    Checking icu_normalizer v2.4.0
   Compiling async-trait v0.1.92
    Checking wasmtime-internal-component-util v51.0.0
    Checking either v1.19.0
    Checking wasmtime-environ v51.0.0
    Checking idna_adapter v1.2.2
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking idna v1.1.0
    Checking itertools v0.14.0
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Checking apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
    Checking url v2.5.8
    Checking rayon v1.12.0
    Checking apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking once_cell v1.21.4
    Checking apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
    Checking apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
error: call to `std::mem::drop` with a value that does not implement `Drop`. Dropping such a type only extends its contained lifetimes
   --> net\src\lib.rs:106:9
    |
106 |         drop(p.chan.take());
    |         ^^^^^^^^^^^^^^^^^^^
    |
note: argument has type `std::option::Option<apiclient_sandbox::Channel>`
   --> net\src\lib.rs:106:14
    |
106 |         drop(p.chan.take());
    |              ^^^^^^^^^^^^^
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#drop_non_drop
    = note: `-D clippy::drop-non-drop` implied by `-D warnings`
    = help: to override `-D warnings` add `#[allow(clippy::drop_non_drop)]`

error: call to `std::mem::drop` with a value that does not implement `Drop`. Dropping such a type only extends its contained lifetimes
   --> net\src\lib.rs:216:9
    |
216 |         drop(self.chan.take());
    |         ^^^^^^^^^^^^^^^^^^^^^^
    |
note: argument has type `std::option::Option<apiclient_sandbox::Channel>`
   --> net\src\lib.rs:216:14
    |
216 |         drop(self.chan.take());
    |              ^^^^^^^^^^^^^^^^
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#drop_non_drop

error: could not compile `apiclient-net` (lib) due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process
exit: 101
seconds: 417
```
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling itertools v0.14.0
   Compiling cranelift-native v0.138.0
   Compiling cranelift-frontend v0.138.0
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling rayon v1.12.0
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling once_cell v1.21.4
   Compiling wasmtime v51.0.0
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
error[E0425]: cannot find type `clockid_t` in crate `libc`
  --> engine\src\imports.rs:69:20
   |
69 | fn clock(id: libc::clockid_t) -> libc::timespec {
   |                    ^^^^^^^^^
   |
  ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\windows\mod.rs:17:1
   |
17 | pub type clock_t = i32;
   | ---------------- similarly named type alias `clock_t` defined here
   |
help: a type alias with a similar name exists
   |
69 - fn clock(id: libc::clockid_t) -> libc::timespec {
69 + fn clock(id: libc::clock_t) -> libc::timespec {
   |

error[E0425]: cannot find function `clock_gettime` in crate `libc`
  --> engine\src\imports.rs:75:29
   |
75 |     let rc = unsafe { libc::clock_gettime(id, &mut ts) };
   |                             ^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `CLOCK_REALTIME` in crate `libc`
  --> engine\src\imports.rs:89:20
   |
89 |         0 => libc::CLOCK_REALTIME,
   |                    ^^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `CLOCK_MONOTONIC` in crate `libc`
  --> engine\src\imports.rs:90:24
   |
90 |         1..=3 => libc::CLOCK_MONOTONIC,
   |                        ^^^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `CLOCK_REALTIME` in crate `libc`
   --> engine\src\imports.rs:108:26
    |
108 |     let ts = clock(libc::CLOCK_REALTIME);
    |                          ^^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find function `getrandom` in crate `libc`
   --> engine\src\imports.rs:186:32
    |
186 |         let k = unsafe { libc::getrandom(rest.as_mut_ptr().cast(), rest.len(), 0) };
    |                                ^^^^^^^^^ not found in `libc`

error[E0425]: cannot find function `gmtime_r` in crate `libc`
   --> engine\src\imports.rs:210:28
    |
210 |     let r = unsafe { libc::gmtime_r(&tt, &mut tm) };
    |                            ^^^^^^^^
    |
   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\windows\mod.rs:433:13
    |
433 |             pub fn gmtime_s(destTime: *mut tm, srcTime: *const time_t) -> c_int;
    |             -------------------------------------------------------------------- similarly named function `gmtime_s` defined here
    |
help: a function with a similar name exists
    |
210 -     let r = unsafe { libc::gmtime_r(&tt, &mut tm) };
210 +     let r = unsafe { libc::gmtime_s(&tt, &mut tm) };
    |

For more information about this error, try `rustc --explain E0425`.
error: could not compile `apiclient-engine` (lib) due to 7 previous errors
warning: build failed, waiting for other jobs to finish...
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 101
seconds: 0
```
error[E0425]: cannot find function `syscall` in crate `libc`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:146:24
    |
146 |         unsafe { libc::syscall(libc::SYS_getpriority, libc::PRIO_USER, 0) };
    |                        ^^^^^^^ not found in `libc`

error[E0425]: cannot find value `SYS_getpriority` in crate `libc`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:146:38
    |
146 |         unsafe { libc::syscall(libc::SYS_getpriority, libc::PRIO_USER, 0) };
    |                                      ^^^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `PRIO_USER` in crate `libc`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:146:61
    |
146 |         unsafe { libc::syscall(libc::SYS_getpriority, libc::PRIO_USER, 0) };
    |                                                             ^^^^^^^^^ not found in `libc`

error[E0425]: cannot find function `syscall` in crate `libc`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:152:24
    |
152 |         unsafe { libc::syscall(libc::SYS_getpriority, libc::PRIO_PROCESS, 0) };
    |                        ^^^^^^^ not found in `libc`

error[E0425]: cannot find value `SYS_getpriority` in crate `libc`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:152:38
    |
152 |         unsafe { libc::syscall(libc::SYS_getpriority, libc::PRIO_PROCESS, 0) };
    |                                      ^^^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `PRIO_PROCESS` in crate `libc`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:152:61
    |
152 |         unsafe { libc::syscall(libc::SYS_getpriority, libc::PRIO_PROCESS, 0) };
    |                                                             ^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `SIGSYS` in crate `libc`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:159:36
    |
159 |         armed == End::Signal(libc::SIGSYS) && control == End::Exit(0),
    |                                    ^^^^^^ not found in `libc`

error[E0425]: cannot find function `kill` in crate `libc`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:214:32
    |
214 |         let r = unsafe { libc::kill(parent, 0) };
    |                                ^^^^ not found in `libc`

error[E0425]: cannot find function `getuid` in crate `libc`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:235:54
    |
235 |     let (pid, uid) = unsafe { (libc::getpid(), libc::getuid()) };
    |                                                      ^^^^^^
    |
   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\windows\mod.rs:550:5
    |
550 |     pub fn getpid() -> c_int;
    |     ------------------------- similarly named function `getpid` defined here
    |
help: a function with a similar name exists
    |
235 -     let (pid, uid) = unsafe { (libc::getpid(), libc::getuid()) };
235 +     let (pid, uid) = unsafe { (libc::getpid(), libc::getpid()) };
    |

error[E0425]: cannot find function `syscall` in crate `libc`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:264:28
    |
264 |     let r = unsafe { libc::syscall(libc::SYS_capget, header.as_ptr(), data.as_mut_ptr()) };
    |                            ^^^^^^^ not found in `libc`

error[E0425]: cannot find value `SYS_capget` in crate `libc`
   --> sandbox\..\..\testing\native\sandbox_probe.rs:264:42
    |
264 |     let r = unsafe { libc::syscall(libc::SYS_capget, header.as_ptr(), data.as_mut_ptr()) };
    |                                          ^^^^^^^^^^ not found in `libc`

Some errors have detailed explanations: E0425, E0433.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 34 previous errors
```

red steps: 3
