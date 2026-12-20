# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: bebc9b53f649944ddbab8070a6855758130f08c9
run: https://github.com/NDevTK/APIClient/actions/runs/50675687743 attempt 1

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

## fmt
command: cargo fmt --check
exit: 0
seconds: 3
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --all-targets -- -D warnings
exit: 101
seconds: 128
```
   Compiling ref-cast-impl v1.0.27
    Checking errno v0.3.15
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
    Checking foreign-types-shared v0.3.1
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
    Checking tracing-core v0.1.36
    Checking pin-project-lite v0.2.18
    Checking bitflags v1.3.2
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
    Checking dispatch v0.2.0
    Checking objc2-foundation v0.2.2
    Checking tracing v0.1.44
    Checking core-graphics-types v0.1.3
    Checking foreign-types v0.5.0
    Checking rayon v1.12.0
    Checking objc2-foundation v0.3.2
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

error[E0609]: no field `ifru_ifindex` on type `libc::__c_anonymous_ifr_ifru`
   --> net/src/dns_config_service_linux.rs:108:43
    |
108 |     let index = unsafe { request.ifr_ifru.ifru_ifindex };
    |                                           ^^^^^^^^^^^^ unknown field
    |
    = note: available fields are: `ifru_addr`, `ifru_dstaddr`, `ifru_broadaddr`, `ifru_flags`, `ifru_metrics` ... and 11 others

    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking once_cell v1.21.4
Some errors have detailed explanations: E0425, E0432, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `apiclient-net` (lib) due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
418-    Checking foreign-types v0.5.0
419-    Checking rayon v1.12.0
420-    Checking objc2-foundation v0.3.2
421:error[E0432]: unresolved import `apiclient_net_stack::socket::transport_client_socket_pool`
422-  --> net/src/protocol.rs:23:38
423-   |
424-23 | pub use apiclient_net_stack::socket::transport_client_socket_pool::{
425-   |                                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ could not find `transport_client_socket_pool` in `socket`
426-   |
427-note: found an item that was configured out
428-  --> net_stack/src/socket/mod.rs:23:9
429-   |
430-22 | #[cfg(any(target_os = "linux", windows))]
431-   |          ------------------------------ the item is gated here
432-23 | pub mod transport_client_socket_pool;
433-   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
434-
435:error[E0425]: cannot find value `SOCK_CLOEXEC` in crate `libc`
436-    --> net/src/dns_config_service_linux.rs:92:76
437-     |
438-  92 |     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
439-     |                                                                            ^^^^^^^^^^^^
440-     |
441-    ::: /Users/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/libc-0.2.191/src/unix/bsd/apple/mod.rs:2301:1
442-     |
443-2301 | pub const O_CLOEXEC: c_int = 0x01000000;
444-     | -------------------------- similarly named constant `O_CLOEXEC` defined here
445-     |
446-help: a constant with a similar name exists
447-     |
448-  92 -     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
449-  92 +     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::O_CLOEXEC, 0) };
450-     |
451-
452:error[E0425]: cannot find value `SIOCGIFINDEX` in crate `libc`
453-   --> net/src/dns_config_service_linux.rs:104:55
454-    |
455-104 |     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
456-    |                                                       ^^^^^^^^^^^^
457-    |
458-   ::: /Users/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/libc-0.2.191/src/unix/bsd/mod.rs:449:1
459-    |
460-449 | pub const SIOCGIFADDR: c_ulong = 0xc0206921;
461-    | ------------------------------ similarly named constant `SIOCGIFADDR` defined here
462-    |
463-help: a constant with a similar name exists
464-    |
465-104 -     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
466-104 +     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFADDR, &mut request) } < 0 {
467-    |
468-
469:error[E0609]: no field `ifru_ifindex` on type `libc::__c_anonymous_ifr_ifru`
470-   --> net/src/dns_config_service_linux.rs:108:43
471-    |
472-108 |     let index = unsafe { request.ifr_ifru.ifru_ifindex };
473-    |                                           ^^^^^^^^^^^^ unknown field
474-    |
475-    = note: available fields are: `ifru_addr`, `ifru_dstaddr`, `ifru_broadaddr`, `ifru_flags`, `ifru_metrics` ... and 11 others
476-
477-    Checking wasmtime-internal-jit-icache-coherence v51.0.0
478-    Checking once_cell v1.21.4
479-Some errors have detailed explanations: E0425, E0432, E0609.
480-For more information about an error, try `rustc --explain E0425`.
481:error: could not compile `apiclient-net` (lib) due to 4 previous errors
482-warning: build failed, waiting for other jobs to finish...
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 1
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.27s
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 352
```
   Compiling crossbeam-epoch v0.9.21
   Compiling objc2 v0.6.5
   Compiling objc-sys v0.3.5
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling either v1.19.0
   Compiling wasmtime-environ v51.0.0
   Compiling objc2 v0.5.3
   Compiling objc2-core-foundation v0.3.2
   Compiling crossbeam-deque v0.8.8
   Compiling mach2 v0.6.0
   Compiling core-foundation-sys v0.8.7
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling core-foundation v0.9.4
   Compiling cranelift-native v0.138.0
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling rayon-core v1.13.0
   Compiling block2 v0.5.1
   Compiling itertools v0.14.0
   Compiling cranelift-frontend v0.138.0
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
146-   Compiling block2 v0.5.1
147-   Compiling itertools v0.14.0
148-   Compiling cranelift-frontend v0.138.0
149:error[E0432]: unresolved import `apiclient_net_stack::socket::transport_client_socket_pool`
150-  --> net/src/protocol.rs:23:38
151-   |
152-23 | pub use apiclient_net_stack::socket::transport_client_socket_pool::{
153-   |                                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ could not find `transport_client_socket_pool` in `socket`
154-   |
155-note: found an item that was configured out
156-  --> net_stack/src/socket/mod.rs:23:9
157-   |
158-22 | #[cfg(any(target_os = "linux", windows))]
159-   |          ------------------------------ the item is gated here
160-23 | pub mod transport_client_socket_pool;
161-   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
162-
163:error[E0425]: cannot find value `SOCK_CLOEXEC` in crate `libc`
164-    --> net/src/dns_config_service_linux.rs:92:76
165-     |
166-  92 |     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
167-     |                                                                            ^^^^^^^^^^^^
168-     |
169-    ::: /Users/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/libc-0.2.191/src/unix/bsd/apple/mod.rs:2301:1
170-     |
171-2301 | pub const O_CLOEXEC: c_int = 0x01000000;
172-     | -------------------------- similarly named constant `O_CLOEXEC` defined here
173-     |
174-help: a constant with a similar name exists
175-     |
176-  92 -     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
177-  92 +     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::O_CLOEXEC, 0) };
178-     |
179-
180:error[E0425]: cannot find value `SIOCGIFINDEX` in crate `libc`
181-   --> net/src/dns_config_service_linux.rs:104:55
182-    |
183-104 |     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
184-    |                                                       ^^^^^^^^^^^^
185-    |
186-   ::: /Users/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/libc-0.2.191/src/unix/bsd/mod.rs:449:1
187-    |
188-449 | pub const SIOCGIFADDR: c_ulong = 0xc0206921;
189-    | ------------------------------ similarly named constant `SIOCGIFADDR` defined here
190-    |
191-help: a constant with a similar name exists
192-    |
193-104 -     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
194-104 +     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFADDR, &mut request) } < 0 {
195-    |
196-
197:error[E0609]: no field `ifru_ifindex` on type `__c_anonymous_ifr_ifru`
198-   --> net/src/dns_config_service_linux.rs:108:43
199-    |
200-108 |     let index = unsafe { request.ifr_ifru.ifru_ifindex };
201-    |                                           ^^^^^^^^^^^^ unknown field
202-    |
203-    = note: available fields are: `ifru_addr`, `ifru_dstaddr`, `ifru_broadaddr`, `ifru_flags`, `ifru_metrics` ... and 11 others
204-
205-Some errors have detailed explanations: E0425, E0432, E0609.
206-For more information about an error, try `rustc --explain E0425`.
207:error: could not compile `apiclient-net` (lib) due to 4 previous errors
208-warning: build failed, waiting for other jobs to finish...
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 9
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.36s
     Running `target/host-dev/examples/sandbox_probe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=1", Some(Ended(Code(0))), "ok")	"ok"	holds
engine role sealed: exec	Code(126)	Code(0)	holds
network role sealed: exec	Code(126)	Code(0)	holds
Seatbelt: the engine role reads no file	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: the network role reads the file its spawn grants and no other	("granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: TCP connect, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: UDP send, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: bind, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: a signal to another process, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: fork, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
a sandbox ends with its spawner	"spawner ended at once: ended; after its lockdown: ended"	"alive=true,true"	holds
the program's signal and its exit	Terminated(6)	(Code(0), Code(0))	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
```
ran:
```
     Running `target/host-dev/examples/sandbox_probe`
```

## wire
command: bash -c chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
  && node ../testing/wire_native.mjs --chrome "$chrome" - /Users/runner/work/_temp/cft
exit: 1
seconds: 74
```
   Compiling aes-gcm v0.11.1
   Compiling idna v1.1.0
   Compiling p256 v0.14.0
   Compiling p384 v0.14.0
   Compiling p521 v0.14.0
   Compiling base64 v0.22.1
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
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
file:///Users/runner/work/APIClient/APIClient/engine/native_host.mjs:187
    throw new Error("[native-host] cargo did not build and install the binary " + name);
          ^

Error: [native-host] cargo did not build and install the binary apiclient-net-process
    at hostBin (file:///Users/runner/work/APIClient/APIClient/engine/native_host.mjs:187:11)
    at file:///Users/runner/work/APIClient/APIClient/testing/wire_native.mjs:28:20
    at ModuleJob.run (node:internal/modules/esm/module_job:561:25)
    at async node:internal/modules/esm/loader:647:26
    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:101:5)

Node.js v24.24.0
```
reasons:
```
85-   Compiling base64 v0.22.1
86-   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
87-   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
88:error[E0432]: unresolved import `apiclient_net_stack::socket::transport_client_socket_pool`
89-  --> net/src/protocol.rs:23:38
90-   |
91-23 | pub use apiclient_net_stack::socket::transport_client_socket_pool::{
92-   |                                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ could not find `transport_client_socket_pool` in `socket`
93-   |
94-note: found an item that was configured out
95-  --> net_stack/src/socket/mod.rs:23:9
96-   |
97-22 | #[cfg(any(target_os = "linux", windows))]
98-   |          ------------------------------ the item is gated here
99-23 | pub mod transport_client_socket_pool;
100-   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
101-
102:error[E0425]: cannot find value `SOCK_CLOEXEC` in crate `libc`
103-    --> net/src/dns_config_service_linux.rs:92:76
104-     |
105-  92 |     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
106-     |                                                                            ^^^^^^^^^^^^
107-     |
108-    ::: /Users/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/libc-0.2.191/src/unix/bsd/apple/mod.rs:2301:1
109-     |
110-2301 | pub const O_CLOEXEC: c_int = 0x01000000;
111-     | -------------------------- similarly named constant `O_CLOEXEC` defined here
112-     |
113-help: a constant with a similar name exists
114-     |
115-  92 -     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
116-  92 +     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::O_CLOEXEC, 0) };
117-     |
118-
119:error[E0425]: cannot find value `SIOCGIFINDEX` in crate `libc`
120-   --> net/src/dns_config_service_linux.rs:104:55
121-    |
122-104 |     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
123-    |                                                       ^^^^^^^^^^^^
124-    |
125-   ::: /Users/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/libc-0.2.191/src/unix/bsd/mod.rs:449:1
126-    |
127-449 | pub const SIOCGIFADDR: c_ulong = 0xc0206921;
128-    | ------------------------------ similarly named constant `SIOCGIFADDR` defined here
129-    |
130-help: a constant with a similar name exists
131-    |
132-104 -     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
133-104 +     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFADDR, &mut request) } < 0 {
134-    |
135-
136:error[E0609]: no field `ifru_ifindex` on type `__c_anonymous_ifr_ifru`
137-   --> net/src/dns_config_service_linux.rs:108:43
138-    |
139-108 |     let index = unsafe { request.ifr_ifru.ifru_ifindex };
140-    |                                           ^^^^^^^^^^^^ unknown field
141-    |
142-    = note: available fields are: `ifru_addr`, `ifru_dstaddr`, `ifru_broadaddr`, `ifru_flags`, `ifru_metrics` ... and 11 others
143-
144-Some errors have detailed explanations: E0425, E0432, E0609.
145-For more information about an error, try `rustc --explain E0425`.
146:error: could not compile `apiclient-net` (lib) due to 4 previous errors
147-warning: build failed, waiting for other jobs to finish...
148-file:///Users/runner/work/APIClient/APIClient/engine/native_host.mjs:187
149-    throw new Error("[native-host] cargo did not build and install the binary " + name);
150-          ^
151-
152-Error: [native-host] cargo did not build and install the binary apiclient-net-process
153-    at hostBin (file:///Users/runner/work/APIClient/APIClient/engine/native_host.mjs:187:11)
154-    at file:///Users/runner/work/APIClient/APIClient/testing/wire_native.mjs:28:20
155-    at ModuleJob.run (node:internal/modules/esm/module_job:561:25)
156-    at async node:internal/modules/esm/loader:647:26
157-    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:101:5)
158-
159-Node.js v24.24.0
```

red steps: 3
