# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: bebc9b53f649944ddbab8070a6855758130f08c9
run: https://github.com/NDevTK/APIClient/actions/runs/50675687743 attempt 1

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

## fmt
command: cargo fmt --check
exit: 0
seconds: 5
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --all-targets -- -D warnings
exit: 101
seconds: 141
```
    Checking cobs v0.3.0
    Checking ghash v0.6.0
    Checking idna v1.1.0
    Checking cranelift-entity v0.138.0
    Checking poly1305 v0.9.1
    Checking chacha20 v0.10.2
    Checking aes v0.9.4
    Checking ctr v0.10.1
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
    Checking allocator-api2 v0.2.22
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Checking fnv v1.0.7
    Checking hashbrown v0.16.1
    Checking bumpalo v3.20.4
    Checking aes-gcm v0.11.1
    Checking chacha20poly1305 v0.11.0
    Checking cranelift-bforest v0.138.0
    Checking postcard v1.2.0
    Checking gimli v0.33.0
    Checking p256 v0.14.0
    Checking p384 v0.14.0
    Checking p521 v0.14.0
    Checking base64 v0.22.1
   Compiling find-msvc-tools v0.1.16
    Checking rustc-hash v2.1.3
   Compiling shlex v2.0.1
    Checking arbitrary v1.5.0
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling cc v1.12.0
    Checking regalloc2 v0.15.3
    Checking cranelift-control v0.138.0
    Checking winapi-util v0.1.11
    Checking semver v1.0.28
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
    Checking wasmparser v0.263.0
error: unused import: `Instant`
  --> net_stack\src\base\message_loop\message_pump_win.rs:21:27
   |
21 | use std::time::{Duration, Instant};
   |                           ^^^^^^^
   |
   = note: `-D unused-imports` implied by `-D warnings`
   = help: to override `-D warnings` add `#[allow(unused_imports)]`

error: unused import: `Cell`
 --> net_stack\src\base\win\object_watcher.rs:6:17
  |
6 | use std::cell::{Cell, RefCell};
  |                 ^^^^

    Checking termcolor v1.4.1
   Compiling wasmtime v51.0.0
    Checking leb128fmt v0.1.0
   Compiling cfg_aliases v0.2.2
   Compiling winit v0.30.12
    Checking wasm-encoder v0.263.0
error: unsafe block missing a safety comment
   --> net_stack\src\base\message_loop\message_pump_win.rs:155:25
    |
155 |                 handle: unsafe { OwnedHandle::from_raw_handle(port) },
    |                         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: consider adding a safety comment on the preceding line
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#undocumented_unsafe_blocks
    = note: requested on the command line with `-D clippy::undocumented-unsafe-blocks`

error: this public function might dereference a raw pointer but is not marked `unsafe`
   --> net_stack\src\base\message_loop\message_pump_win.rs:179:52
    |
179 |         let port = unsafe { CreateIoCompletionPort(file_handle, self.port.raw(), key, 1) };
    |                                                    ^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#not_unsafe_ptr_arg_deref
    = note: `#[deny(clippy::not_unsafe_ptr_arg_deref)]` on by default

    Checking object v0.40.0
error: could not compile `apiclient-net-stack` (lib) due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `apiclient-net-stack` (lib) due to 4 previous errors
```
reasons:
```
352-   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
353-   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
354-    Checking wasmparser v0.263.0
355:error: unused import: `Instant`
356-  --> net_stack\src\base\message_loop\message_pump_win.rs:21:27
357-   |
358-21 | use std::time::{Duration, Instant};
359-   |                           ^^^^^^^
360-   |
361-   = note: `-D unused-imports` implied by `-D warnings`
362-   = help: to override `-D warnings` add `#[allow(unused_imports)]`
363-
364:error: unused import: `Cell`
365- --> net_stack\src\base\win\object_watcher.rs:6:17
366-  |
367-6 | use std::cell::{Cell, RefCell};
368-  |                 ^^^^
369-
370-    Checking termcolor v1.4.1
371-   Compiling wasmtime v51.0.0
372-    Checking leb128fmt v0.1.0
373-   Compiling cfg_aliases v0.2.2
374-   Compiling winit v0.30.12
375-    Checking wasm-encoder v0.263.0
376:error: unsafe block missing a safety comment
377-   --> net_stack\src\base\message_loop\message_pump_win.rs:155:25
378-    |
379-155 |                 handle: unsafe { OwnedHandle::from_raw_handle(port) },
380-    |                         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
381-    |
382-    = help: consider adding a safety comment on the preceding line
383-    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#undocumented_unsafe_blocks
384-    = note: requested on the command line with `-D clippy::undocumented-unsafe-blocks`
385-
386:error: this public function might dereference a raw pointer but is not marked `unsafe`
387-   --> net_stack\src\base\message_loop\message_pump_win.rs:179:52
388-    |
389-179 |         let port = unsafe { CreateIoCompletionPort(file_handle, self.port.raw(), key, 1) };
390-    |                                                    ^^^^^^^^^^^
391-    |
392-    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#not_unsafe_ptr_arg_deref
393-    = note: `#[deny(clippy::not_unsafe_ptr_arg_deref)]` on by default
394-
395-    Checking object v0.40.0
396:error: could not compile `apiclient-net-stack` (lib) due to 4 previous errors
397-warning: build failed, waiting for other jobs to finish...
398:error: could not compile `apiclient-net-stack` (lib) due to 4 previous errors
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 8
```
    Checking typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Checking windows-sys v0.61.2
    Checking generic-array v0.14.7
    Checking crypto-common v0.1.7
    Checking block-buffer v0.10.4
    Checking digest v0.10.7
    Checking sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 7.52s
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 607
```
   --> net\src\host_resolver_system_task.rs:151:38
    |
151 |         AddressFamily::Ipv4 => libc::AF_INET,
    |                                      ^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AF_INET6` in crate `libc`
   --> net\src\host_resolver_system_task.rs:152:38
    |
152 |         AddressFamily::Ipv6 => libc::AF_INET6,
    |                                      ^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
   --> net\src\host_resolver_system_task.rs:154:28
    |
154 |     hints.ai_flags = libc::AI_ADDRCONFIG;
    |                            ^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
   --> net\src\host_resolver_system_task.rs:156:34
    |
156 |         hints.ai_flags &= !libc::AI_ADDRCONFIG;
    |                                  ^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_CANONNAME` in crate `libc`
   --> net\src\host_resolver_system_task.rs:159:33
    |
159 |         hints.ai_flags |= libc::AI_CANONNAME;
    |                                 ^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `SOCK_STREAM` in crate `libc`
   --> net\src\host_resolver_system_task.rs:162:31
    |
162 |     hints.ai_socktype = libc::SOCK_STREAM;
    |                               ^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AF_UNSPEC` in crate `libc`
   --> net\src\host_resolver_system_task.rs:166:34
    |
166 |         hints.ai_family != libc::AF_UNSPEC || hints.ai_flags & libc::AI_ADDRCONFIG != 0;
    |                                  ^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
   --> net\src\host_resolver_system_task.rs:166:70
    |
166 |         hints.ai_family != libc::AF_UNSPEC || hints.ai_flags & libc::AI_ADDRCONFIG != 0;
    |                                                                      ^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AF_UNSPEC` in crate `libc`
   --> net\src\host_resolver_system_task.rs:174:37
    |
174 |             hints.ai_family = libc::AF_UNSPEC;
    |                                     ^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
   --> net\src\host_resolver_system_task.rs:177:35
    |
177 |         if hints.ai_flags & libc::AI_ADDRCONFIG != 0 {
    |                                   ^^^^^^^^^^^^^ not found in `libc`

error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
   --> net\src\host_resolver_system_task.rs:178:38
    |
178 |             hints.ai_flags &= !libc::AI_ADDRCONFIG;
    |                                      ^^^^^^^^^^^^^ not found in `libc`

error[E0599]: no method named `as_bytes` found for struct `OsString` in the current scope
  --> net\src\dns_config_service_linux.rs:67:33
   |
67 |         .map(|(_, value)| value.as_bytes().to_vec())
   |                                 ^^^^^^^^
   |
help: there is a method `as_encoded_bytes` with a similar name
   |
67 |         .map(|(_, value)| value.as_encoded_bytes().to_vec())
   |                                    ++++++++

Some errors have detailed explanations: E0425, E0432, E0433, E0531, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `apiclient-net` (lib) due to 41 previous errors
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
158-   Compiling cranelift-frontend v0.138.0
159-   Compiling cranelift-native v0.138.0
160-   Compiling itertools v0.14.0
161:error[E0433]: cannot find `unix` in `os`
162- --> net\src\dns_config_service_linux.rs:9:14
163-  |
164-9 | use std::os::unix::ffi::OsStrExt;
165-  |              ^^^^ could not find `unix` in `os`
166-  |
167-note: found an item that was configured out
168- --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:29:4
169-  |
170-  = note: the item is gated here
171-note: found an item that was configured out
172- --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:84:40
173-  |
174-  = note: the item is gated here
175-
176:error[E0432]: unresolved import `std::os::fd`
177- --> net\src\dns_config_service_linux.rs:8:14
178-  |
179-8 | use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
180-  |              ^^ could not find `fd` in `os`
181-  |
182-note: found an item that was configured out
183- --> /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:187:9
184- ::: /rustc/2d8144b7880597b6e6d3dfd63a9a9efae3f533d3/library\std\src\os\mod.rs:194:1
185-  |
186-  = note: the item is gated here
187-
188:error[E0425]: cannot find type `utsname` in crate `libc`
189-  --> net\src\dns_config_service_linux.rs:73:25
190-   |
191-73 |     let mut name: libc::utsname = unsafe { std::mem::zeroed() };
192-   |                         ^^^^^^^ not found in `libc`
193-
194:error[E0425]: cannot find function `uname` in crate `libc`
195-  --> net\src\dns_config_service_linux.rs:75:23
196-   |
197-75 |     if unsafe { libc::uname(&mut name) } != 0 {
198-   |                       ^^^^^ not found in `libc`
199-
200:error[E0425]: cannot find value `IFNAMSIZ` in crate `libc`
201-  --> net\src\dns_config_service_linux.rs:88:28
202-   |
203-88 |     if name.len() >= libc::IFNAMSIZ || name.contains(&0) {
204-   |                            ^^^^^^^^ not found in `libc`
205-
206:error[E0425]: cannot find value `AF_INET` in crate `libc`
207-  --> net\src\dns_config_service_linux.rs:92:42
208-   |
209-92 |     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
210-   |                                          ^^^^^^^ not found in `libc`
211-
212:error[E0425]: cannot find value `SOCK_DGRAM` in crate `libc`
213-  --> net\src\dns_config_service_linux.rs:92:57
214-   |
215-92 |     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
216-   |                                                         ^^^^^^^^^^ not found in `libc`
217-
218:error[E0425]: cannot find value `SOCK_CLOEXEC` in crate `libc`
219-  --> net\src\dns_config_service_linux.rs:92:76
220-   |
221-92 |     let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
222-   |                                                                            ^^^^^^^^^^^^ not found in `libc`
223-
224:error[E0425]: cannot find type `ifreq` in crate `libc`
225-  --> net\src\dns_config_service_linux.rs:99:28
226-   |
227-99 |     let mut request: libc::ifreq = unsafe { std::mem::zeroed() };
228-   |                            ^^^^^ not found in `libc`
229-
230:error[E0425]: cannot find function `ioctl` in crate `libc`
231-   --> net\src\dns_config_service_linux.rs:104:23
232-    |
233-104 |     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
234-    |                       ^^^^^ not found in `libc`
235-
236:error[E0425]: cannot find value `SIOCGIFINDEX` in crate `libc`
237-   --> net\src\dns_config_service_linux.rs:104:55
238-    |
239-104 |     if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
240-    |                                                       ^^^^^^^^^^^^ not found in `libc`
241-
242:error[E0425]: cannot find type `addrinfo` in crate `libc`
243-  --> net\src\host_resolver_system_task.rs:28:20
244-   |
245-28 |     ai: *mut libc::addrinfo,
246-   |                    ^^^^^^^^ not found in `libc`
247-
248:error[E0425]: cannot find function `freeaddrinfo` in crate `libc`
249-  --> net\src\host_resolver_system_task.rs:34:24
250-   |
251-34 |         unsafe { libc::freeaddrinfo(self.ai) };
252-   |                        ^^^^^^^^^^^^ not found in `libc`
253-
254:error[E0425]: cannot find type `addrinfo` in crate `libc`
255-  --> net\src\host_resolver_system_task.rs:49:42
256-   |
257-49 |     pub fn get(host: &str, hints: &libc::addrinfo) -> AddressInfoAndResult {
258-   |                                          ^^^^^^^^ not found in `libc`
259-
260:error[E0425]: cannot find value `EAI_NONAME` in crate `libc`
261-  --> net\src\host_resolver_system_task.rs:57:56
262-   |
263-57 |             return failed(ERR_NAME_NOT_RESOLVED, libc::EAI_NONAME);
264-   |                                                        ^^^^^^^^^^ not found in `libc`
265-
266:error[E0425]: cannot find type `addrinfo` in crate `libc`
267-  --> net\src\host_resolver_system_task.rs:59:32
268-   |
269-59 |         let mut ai: *mut libc::addrinfo = std::ptr::null_mut();
270-   |                                ^^^^^^^^ not found in `libc`
271-
272:error[E0425]: cannot find function `getaddrinfo` in crate `libc`
273-  --> net\src\host_resolver_system_task.rs:63:28
274-   |
275-63 |             unsafe { libc::getaddrinfo(name.as_ptr(), std::ptr::null(), hints, &mut ai) };
276-   |                            ^^^^^^^^^^^ not found in `libc`
277-
278:error[E0425]: cannot find value `EAI_NONAME` in crate `libc`
279-  --> net\src\host_resolver_system_task.rs:65:46
280-   |
281-65 |             let error = if os_error != libc::EAI_NONAME && os_error != libc::EAI_NODATA {
282-   |                                              ^^^^^^^^^^ not found in `libc`
283-
284:error[E0425]: cannot find value `EAI_NODATA` in crate `libc`
285-   --> net\src\host_resolver_system_task.rs:65:78
286-    |
287- 65 |             let error = if os_error != libc::EAI_NONAME && os_error != libc::EAI_NODATA {
288-    |                                                                              ^^^^^^^^^^
289-    |
290-   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\windows\mod.rs:216:1
291-    |
292-216 | pub const ENODATA: c_int = 120;
293-    | ------------------------ similarly named constant `ENODATA` defined here
294-    |
295-help: a constant with a similar name exists
296-    |
297- 65 -             let error = if os_error != libc::EAI_NONAME && os_error != libc::EAI_NODATA {
298- 65 +             let error = if os_error != libc::EAI_NONAME && os_error != libc::ENODATA {
299-    |
300-
301:error[E0425]: cannot find type `addrinfo` in crate `libc`
302-  --> net\src\host_resolver_system_task.rs:81:54
303-   |
304-81 |     fn entries(&self) -> impl Iterator<Item = &libc::addrinfo> {
305-   |                                                      ^^^^^^^^ not found in `libc`
306-
307:error[E0425]: cannot find type `addrinfo` in crate `libc`
308-   --> net\src\host_resolver_system_task.rs:120:28
309-    |
310-120 | fn ip_end_point(ai: &libc::addrinfo) -> Option<SocketAddr> {
311-    |                            ^^^^^^^^ not found in `libc`
312-
313:error[E0531]: cannot find unit struct, unit variant or constant `AF_INET` in crate `libc`
314-   --> net\src\host_resolver_system_task.rs:123:15
315-    |
316-123 |         libc::AF_INET if len >= std::mem::size_of::<libc::sockaddr_in>() => {
317-    |               ^^^^^^^ not found in `libc`
318-
319:error[E0425]: cannot find type `sockaddr_in` in crate `libc`
320-   --> net\src\host_resolver_system_task.rs:123:59
321-    |
322-123 |         libc::AF_INET if len >= std::mem::size_of::<libc::sockaddr_in>() => {
323-    |                                                           ^^^^^^^^^^^
324-    |
325-   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\macros.rs:200:9
326-    |
327-200 |         $pub struct $i { $($field)* }
328-    |         -------------- similarly named struct `sockaddr` defined here
329-    |
330-help: a struct with a similar name exists
331-    |
332-123 -         libc::AF_INET if len >= std::mem::size_of::<libc::sockaddr_in>() => {
333-123 +         libc::AF_INET if len >= std::mem::size_of::<libc::sockaddr>() => {
334-    |
335-
336:error[E0425]: cannot find type `sockaddr_in` in crate `libc`
337-   --> net\src\host_resolver_system_task.rs:125:60
338-    |
339-125 |             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr_in) };
340-    |                                                            ^^^^^^^^^^^
341-    |
342-   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\macros.rs:200:9
343-    |
344-200 |         $pub struct $i { $($field)* }
345-    |         -------------- similarly named struct `sockaddr` defined here
346-    |
347-help: a struct with a similar name exists
348-    |
349-125 -             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr_in) };
350-125 +             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr) };
351-    |
352-
353:error[E0531]: cannot find unit struct, unit variant or constant `AF_INET6` in crate `libc`
354-   --> net\src\host_resolver_system_task.rs:129:15
355-    |
356-129 |         libc::AF_INET6 if len >= std::mem::size_of::<libc::sockaddr_in6>() => {
357-    |               ^^^^^^^^ not found in `libc`
358-
359:error[E0425]: cannot find type `sockaddr_in6` in crate `libc`
360-   --> net\src\host_resolver_system_task.rs:129:60
361-    |
362-129 |         libc::AF_INET6 if len >= std::mem::size_of::<libc::sockaddr_in6>() => {
363-    |                                                            ^^^^^^^^^^^^
364-    |
365-   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\macros.rs:200:9
366-    |
367-200 |         $pub struct $i { $($field)* }
368-    |         -------------- similarly named struct `sockaddr` defined here
369-    |
370-help: a struct with a similar name exists
371-    |
372-129 -         libc::AF_INET6 if len >= std::mem::size_of::<libc::sockaddr_in6>() => {
373-129 +         libc::AF_INET6 if len >= std::mem::size_of::<libc::sockaddr>() => {
374-    |
375-
376:error[E0425]: cannot find type `sockaddr_in6` in crate `libc`
377-   --> net\src\host_resolver_system_task.rs:131:60
378-    |
379-131 |             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr_in6) };
380-    |                                                            ^^^^^^^^^^^^
381-    |
382-   ::: C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libc-0.2.191\src\macros.rs:200:9
383-    |
384-200 |         $pub struct $i { $($field)* }
385-    |         -------------- similarly named struct `sockaddr` defined here
386-    |
387-help: a struct with a similar name exists
388-    |
389-131 -             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr_in6) };
390-131 +             let a = unsafe { &*(ai.ai_addr as *const libc::sockaddr) };
391-    |
392-
393:error[E0425]: cannot find type `addrinfo` in crate `libc`
394-   --> net\src\host_resolver_system_task.rs:148:26
395-    |
396-148 |     let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
397-    |                          ^^^^^^^^ not found in `libc`
398-
399:error[E0425]: cannot find value `AF_UNSPEC` in crate `libc`
400-   --> net\src\host_resolver_system_task.rs:150:45
401-    |
402-150 |         AddressFamily::Unspecified => libc::AF_UNSPEC,
403-    |                                             ^^^^^^^^^ not found in `libc`
404-
405:error[E0425]: cannot find value `AF_INET` in crate `libc`
406-   --> net\src\host_resolver_system_task.rs:151:38
407-    |
408-151 |         AddressFamily::Ipv4 => libc::AF_INET,
409-    |                                      ^^^^^^^ not found in `libc`
410-
411:error[E0425]: cannot find value `AF_INET6` in crate `libc`
412-   --> net\src\host_resolver_system_task.rs:152:38
413-    |
414-152 |         AddressFamily::Ipv6 => libc::AF_INET6,
415-    |                                      ^^^^^^^^ not found in `libc`
416-
417:error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
418-   --> net\src\host_resolver_system_task.rs:154:28
419-    |
420-154 |     hints.ai_flags = libc::AI_ADDRCONFIG;
421-    |                            ^^^^^^^^^^^^^ not found in `libc`
422-
423:error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
424-   --> net\src\host_resolver_system_task.rs:156:34
425-    |
426-156 |         hints.ai_flags &= !libc::AI_ADDRCONFIG;
427-    |                                  ^^^^^^^^^^^^^ not found in `libc`
428-
429:error[E0425]: cannot find value `AI_CANONNAME` in crate `libc`
430-   --> net\src\host_resolver_system_task.rs:159:33
431-    |
432-159 |         hints.ai_flags |= libc::AI_CANONNAME;
433-    |                                 ^^^^^^^^^^^^ not found in `libc`
434-
435:error[E0425]: cannot find value `SOCK_STREAM` in crate `libc`
436-   --> net\src\host_resolver_system_task.rs:162:31
437-    |
438-162 |     hints.ai_socktype = libc::SOCK_STREAM;
439-    |                               ^^^^^^^^^^^ not found in `libc`
440-
441:error[E0425]: cannot find value `AF_UNSPEC` in crate `libc`
442-   --> net\src\host_resolver_system_task.rs:166:34
443-    |
444-166 |         hints.ai_family != libc::AF_UNSPEC || hints.ai_flags & libc::AI_ADDRCONFIG != 0;
445-    |                                  ^^^^^^^^^ not found in `libc`
446-
447:error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
448-   --> net\src\host_resolver_system_task.rs:166:70
449-    |
450-166 |         hints.ai_family != libc::AF_UNSPEC || hints.ai_flags & libc::AI_ADDRCONFIG != 0;
451-    |                                                                      ^^^^^^^^^^^^^ not found in `libc`
452-
453:error[E0425]: cannot find value `AF_UNSPEC` in crate `libc`
454-   --> net\src\host_resolver_system_task.rs:174:37
455-    |
456-174 |             hints.ai_family = libc::AF_UNSPEC;
457-    |                                     ^^^^^^^^^ not found in `libc`
458-
459:error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
460-   --> net\src\host_resolver_system_task.rs:177:35
461-    |
462-177 |         if hints.ai_flags & libc::AI_ADDRCONFIG != 0 {
463-    |                                   ^^^^^^^^^^^^^ not found in `libc`
464-
465:error[E0425]: cannot find value `AI_ADDRCONFIG` in crate `libc`
466-   --> net\src\host_resolver_system_task.rs:178:38
467-    |
468-178 |             hints.ai_flags &= !libc::AI_ADDRCONFIG;
469-    |                                      ^^^^^^^^^^^^^ not found in `libc`
470-
471:error[E0599]: no method named `as_bytes` found for struct `OsString` in the current scope
472-  --> net\src\dns_config_service_linux.rs:67:33
473-   |
474-67 |         .map(|(_, value)| value.as_bytes().to_vec())
475-   |                                 ^^^^^^^^
476-   |
477-help: there is a method `as_encoded_bytes` with a similar name
478-   |
479-67 |         .map(|(_, value)| value.as_encoded_bytes().to_vec())
480-   |                                    ++++++++
481-
482-Some errors have detailed explanations: E0425, E0432, E0433, E0531, E0599.
483-For more information about an error, try `rustc --explain E0425`.
484:error: could not compile `apiclient-net` (lib) due to 41 previous errors
485-warning: build failed, waiting for other jobs to finish...
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 16
```
   Compiling typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 10.15s
     Running `target\host-dev\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=10013", Some(Ended(Code(0))), "ok")	"ok"	holds
engine role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("0|5", Code(0))	0	holds
lockdown token: a file Users may read	("5", Code(0))	"0"	holds
win32k lockdown: user32.dll does not load	("1114", Code(0))	("0", Code(0))	holds
alternate desktop	("sbox_alternate_desktop_0x18B8|sbox_alternate_desktop_0x18B8", Code(0))	"Default"	holds
AppContainer: a file granted to the network role's package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
low-privilege AppContainer: a file granted to every app package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
```
ran:
```
     Running `target\host-dev\examples\sandbox_probe.exe`
```

## wire
command: bash -c chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
  && node ../testing/wire_native.mjs --chrome "$chrome" - D:\a\_temp/cft
exit: 127
seconds: 2
```
../testing/ci/chrome_for_testing.sh: line 16: unzip: command not found
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 3
