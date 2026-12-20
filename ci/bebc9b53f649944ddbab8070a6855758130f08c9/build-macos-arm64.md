# Darwin host build
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: bebc9b53f649944ddbab8070a6855758130f08c9
run: https://github.com/NDevTK/APIClient/actions/runs/50675687743 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 1
```
info: syncing channel updates for 1.97.0-aarch64-apple-darwin
info: latest update on 2026-07-09 for version 1.97.0 (2d8144b78 2026-07-07)
info: downloading 2 components
rustc 1.97.0 (2d8144b78 2026-07-07)
binary: rustc
commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3
commit-date: 2026-07-07
host: aarch64-apple-darwin
release: 1.97.0
LLVM version: 22.1.6
```

## build
command: cargo build --locked --release -p apiclient-host -p apiclient-net-process
exit: 101
seconds: 241
```
   Compiling rayon v1.12.0
   Compiling objc2-app-kit v0.2.2
   Compiling core-graphics v0.23.2
   Compiling objc2-core-graphics v0.3.2
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling async-trait v0.1.92
   Compiling ref-cast-impl v1.0.27
   Compiling once_cell v1.21.4
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling smol_str v0.2.2
   Compiling dpi v0.1.2
   Compiling cursor-icon v1.2.0
   Compiling itoa v1.0.19
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling softbuffer v0.4.8
error[E0432]: unresolved import `apiclient_net_stack::socket::transport_client_socket_pool`
  --> net/src/protocol.rs:23:38
   |
23 | pub use apiclient_net_stack::socket::transport_client_socket_pool::{
   |                                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ could not find `transport_client_socket_pool` in `socket`
   |
note: found an item that was configured out
  --> net_stack/src/socket/mod.rs:23:9
   |
22 | #[cfg(any(target_os = "linux", windows))]
   |          ------------------------------ the item is gated here
23 | pub mod transport_client_socket_pool;
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0425]: cannot find value `SOCK_CLOEXEC` in crate `libc`
    --> net/src/dns_config_service_linux.rs:92:76
     |
  92 |     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
     |                                                                            ^^^^^^^^^^^^
     |
    ::: /Users/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/libc-0.2.191/src/unix/bsd/apple/mod.rs:2301:1
     |
2301 | pub const O_CLOEXEC: c_int = 0x01000000;
     | -------------------------- similarly named constant `O_CLOEXEC` defined here
     |
help: a constant with a similar name exists
     |
  92 -     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
  92 +     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::O_CLOEXEC, 0) };
     |

error[E0425]: cannot find value `SIOCGIFINDEX` in crate `libc`
   --> net/src/dns_config_service_linux.rs:104:55
    |
104 |     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
    |                                                       ^^^^^^^^^^^^
    |
   ::: /Users/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/libc-0.2.191/src/unix/bsd/mod.rs:449:1
    |
449 | pub const SIOCGIFADDR: c_ulong = 0xc0206921;
    | ------------------------------ similarly named constant `SIOCGIFADDR` defined here
    |
help: a constant with a similar name exists
    |
104 -     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
104 +     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFADDR, &mut request) } < 0 {
    |

error[E0609]: no field `ifru_ifindex` on type `__c_anonymous_ifr_ifru`
   --> net/src/dns_config_service_linux.rs:108:43
    |
108 |     let index = unsafe { request.ifr_ifru.ifru_ifindex };
    |                                           ^^^^^^^^^^^^ unknown field
    |
    = note: available fields are: `ifru_addr`, `ifru_dstaddr`, `ifru_broadaddr`, `ifru_flags`, `ifru_metrics` ... and 11 others

Some errors have detailed explanations: E0425, E0432, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `apiclient-net` (lib) due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
431-   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
432-   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
433-   Compiling softbuffer v0.4.8
434:error[E0432]: unresolved import `apiclient_net_stack::socket::transport_client_socket_pool`
435-  --> net/src/protocol.rs:23:38
436-   |
437-23 | pub use apiclient_net_stack::socket::transport_client_socket_pool::{
438-   |                                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ could not find `transport_client_socket_pool` in `socket`
439-   |
440-note: found an item that was configured out
441-  --> net_stack/src/socket/mod.rs:23:9
442-   |
443-22 | #[cfg(any(target_os = "linux", windows))]
444-   |          ------------------------------ the item is gated here
445-23 | pub mod transport_client_socket_pool;
446-   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
447-
448:error[E0425]: cannot find value `SOCK_CLOEXEC` in crate `libc`
449-    --> net/src/dns_config_service_linux.rs:92:76
450-     |
451-  92 |     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
452-     |                                                                            ^^^^^^^^^^^^
453-     |
454-    ::: /Users/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/libc-0.2.191/src/unix/bsd/apple/mod.rs:2301:1
455-     |
456-2301 | pub const O_CLOEXEC: c_int = 0x01000000;
457-     | -------------------------- similarly named constant `O_CLOEXEC` defined here
458-     |
459-help: a constant with a similar name exists
460-     |
461-  92 -     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
462-  92 +     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::O_CLOEXEC, 0) };
463-     |
464-
465:error[E0425]: cannot find value `SIOCGIFINDEX` in crate `libc`
466-   --> net/src/dns_config_service_linux.rs:104:55
467-    |
468-104 |     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
469-    |                                                       ^^^^^^^^^^^^
470-    |
471-   ::: /Users/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/libc-0.2.191/src/unix/bsd/mod.rs:449:1
472-    |
473-449 | pub const SIOCGIFADDR: c_ulong = 0xc0206921;
474-    | ------------------------------ similarly named constant `SIOCGIFADDR` defined here
475-    |
476-help: a constant with a similar name exists
477-    |
478-104 -     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
479-104 +     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFADDR, &mut request) } < 0 {
480-    |
481-
482:error[E0609]: no field `ifru_ifindex` on type `__c_anonymous_ifr_ifru`
483-   --> net/src/dns_config_service_linux.rs:108:43
484-    |
485-108 |     let index = unsafe { request.ifr_ifru.ifru_ifindex };
486-    |                                           ^^^^^^^^^^^^ unknown field
487-    |
488-    = note: available fields are: `ifru_addr`, `ifru_dstaddr`, `ifru_broadaddr`, `ifru_flags`, `ifru_metrics` ... and 11 others
489-
490-Some errors have detailed explanations: E0425, E0432, E0609.
491-For more information about an error, try `rustc --explain E0425`.
492:error: could not compile `apiclient-net` (lib) due to 4 previous errors
493-warning: build failed, waiting for other jobs to finish...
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
exit: 1
seconds: 0
```
cp: target/release/apiclient-host: No such file or directory
cp: target/release/apiclient-net-process: No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## apiclient-host --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-host apiclient-host 0b7aa2e96f01c736ac20df9773ab9ce3041b0c2d959e16012659152f44a10b7e
exit: 1
seconds: 0
```
-: /Users/runner/work/_temp/built/apiclient-host: No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version | tr -d "\r")" = "$2 $3" ] - /Users/runner/work/_temp/built/apiclient-net-process apiclient-net-process 0b7aa2e96f01c736ac20df9773ab9ce3041b0c2d959e16012659152f44a10b7e
exit: 1
seconds: 0
```
-: /Users/runner/work/_temp/built/apiclient-net-process: No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## sandbox selftest
command: /Users/runner/work/_temp/built/apiclient-host --sandbox-selftest --net-process /Users/runner/work/_temp/built/apiclient-net-process
exit: 127
seconds: 0
```
../testing/ci/report.sh: line 24: /Users/runner/work/_temp/built/apiclient-host: No such file or directory
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 5
