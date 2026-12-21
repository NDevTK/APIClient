# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: fedb4cf5636dbf97f5091ac4efcd48dca745fac0
run: https://github.com/NDevTK/APIClient/actions/runs/50900785693 attempt 1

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
seconds: 4
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --all-targets -- -D warnings
exit: 101
seconds: 110
```
    Checking sha2 v0.11.3
   Compiling serde_json v1.0.154
    Checking objc2-encode v4.1.0
    Checking digest v0.10.7
    Checking idna_adapter v1.2.2
    Checking polyval v0.7.3
    Checking aead v0.6.1
    Checking cpufeatures v0.2.17
   Compiling rayon-core v1.13.0
    Checking memchr v2.8.3
   Compiling wasmtime-internal-unwinder v51.0.0
    Checking sha2 v0.10.9
    Checking cobs v0.3.0
    Checking ghash v0.6.0
    Checking idna v1.1.0
    Checking cranelift-entity v0.138.0
    Checking poly1305 v0.9.1
    Checking aes v0.9.4
    Checking ctr v0.10.1
    Checking chacha20 v0.10.2
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
    Checking fnv v1.0.7
    Checking hashbrown v0.16.1
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
    Checking allocator-api2 v0.2.22
    Checking bumpalo v3.20.4
    Checking gimli v0.33.0
    Checking aes-gcm v0.11.1
    Checking chacha20poly1305 v0.11.0
    Checking cranelift-bforest v0.138.0
    Checking postcard v1.2.0
    Checking p256 v0.14.0
    Checking p521 v0.14.0
    Checking p384 v0.14.0
   Compiling foreign-types-macros v0.2.4
   Compiling shlex v2.0.1
   Compiling rustix v1.1.6
    Checking rustc-hash v2.1.3
    Checking arbitrary v1.5.0
   Compiling find-msvc-tools v0.1.16
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking base64 v0.22.1
   Compiling cc v1.12.0
    Checking regalloc2 v0.15.3
    Checking cranelift-control v0.138.0
    Checking semver v1.0.28
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
    Checking wasmparser v0.263.0
error: use of deprecated function `libc::mach_task_self`: Use the `mach2` crate instead
  --> net_stack/src/base/message_loop/message_pump_kqueue.rs:90:38
   |
90 |             mach_port_mod_refs(libc::mach_task_self(), self.0, MACH_PORT_RIGHT_RECEIVE, -1)
   |                                      ^^^^^^^^^^^^^^
   |
   = note: `-D deprecated` implied by `-D warnings`
   = help: to override `-D warnings` add `#[allow(deprecated)]`

error: use of deprecated function `libc::mach_task_self`: Use the `mach2` crate instead
   --> net_stack/src/base/message_loop/message_pump_kqueue.rs:244:38
    |
244 |             mach_port_allocate(libc::mach_task_self(), MACH_PORT_RIGHT_RECEIVE, &mut port)
    |                                      ^^^^^^^^^^^^^^

   Compiling wasmtime v51.0.0
error: field `wakeup_buffer` is never read
   --> net_stack/src/base/message_loop/message_pump_kqueue.rs:196:5
    |
191 | pub struct MessagePumpKqueue {
    |            ----------------- field in this struct
...
196 |     wakeup_buffer: Box<UnsafeCell<MachMsgEmptyRcv>>,
    |     ^^^^^^^^^^^^^
    |
    = note: `-D dead-code` implied by `-D warnings`
    = help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`

error: could not compile `apiclient-net-stack` (lib) due to 3 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `apiclient-net-stack` (lib) due to 3 previous errors
```
reasons:
```
375-   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
376-   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
377-    Checking wasmparser v0.263.0
378:error: use of deprecated function `libc::mach_task_self`: Use the `mach2` crate instead
379-  --> net_stack/src/base/message_loop/message_pump_kqueue.rs:90:38
380-   |
381-90 |             mach_port_mod_refs(libc::mach_task_self(), self.0, MACH_PORT_RIGHT_RECEIVE, -1)
382-   |                                      ^^^^^^^^^^^^^^
383-   |
384-   = note: `-D deprecated` implied by `-D warnings`
385-   = help: to override `-D warnings` add `#[allow(deprecated)]`
386-
387:error: use of deprecated function `libc::mach_task_self`: Use the `mach2` crate instead
388-   --> net_stack/src/base/message_loop/message_pump_kqueue.rs:244:38
389-    |
390-244 |             mach_port_allocate(libc::mach_task_self(), MACH_PORT_RIGHT_RECEIVE, &mut port)
391-    |                                      ^^^^^^^^^^^^^^
392-
393-   Compiling wasmtime v51.0.0
394:error: field `wakeup_buffer` is never read
395-   --> net_stack/src/base/message_loop/message_pump_kqueue.rs:196:5
396-    |
397-191 | pub struct MessagePumpKqueue {
398-    |            ----------------- field in this struct
399-...
400-196 |     wakeup_buffer: Box<UnsafeCell<MachMsgEmptyRcv>>,
401-    |     ^^^^^^^^^^^^^
402-    |
403-    = note: `-D dead-code` implied by `-D warnings`
404-    = help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`
405-
406:error: could not compile `apiclient-net-stack` (lib) due to 3 previous errors
407-warning: build failed, waiting for other jobs to finish...
408:error: could not compile `apiclient-net-stack` (lib) due to 3 previous errors
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 1
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.40s
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 958
```

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_net

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_net_stack

running 1 test
test net_stack/src/quiche/http2/decoder/decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBufferSubset (line 148) ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 2 tests
test net_stack/src/quiche/http2/decoder/decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBufferSubset<'a,'b>::new (line 167) - compile fail ... ok
test net_stack/src/quiche/http2/decoder/decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBuffer<'a>::advance_cursor (line 61) - compile fail ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s

all doctests ran in 1.07s; merged doctests compilation took 0.97s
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

error: 1 target failed:
    `-p apiclient-net --lib`
```
ran:
```
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_check-edc7df856e0460ab)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_compositor-ae7810eff0a36d56)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_engine-ef02a43633a0e326)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.67s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-c71cd6a452a749e5)
engine_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_host-074ddc17e105b656)
test result: ok. 98 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
     Running tests/engine_role.rs (target/host-dev/deps/engine_role-457eb9975becdfe8)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net-4ef8b76f1d4fb414)
test result: FAILED. 25 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running ../../testing/native/net_process_ends.rs (target/host-dev/deps/net_process_ends-a494f7f527848640)
net_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_net_process-b4a097b9b486b658)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/net_process_connect_errors.rs (target/host-dev/deps/net_process_connect_errors-07a1cd315af113da)
net_process_connect_errors: every row holds
     Running ../../testing/native/net_process_proxy_auth.rs (target/host-dev/deps/net_process_proxy_auth-2eaf93ef9cd3b472)
net_process_proxy_auth: every row holds
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net_stack-5be7e155bb992a13)
test result: ok. 3405 passed; 0 failed; 26 ignored; 0 measured; 0 filtered out; finished in 2.55s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_sandbox-b0e2672378579136)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_view-5421eabc39cf278e)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_window-cb58af6bbff055df)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_zone-b5c8bf19a70bb495)
test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.49s
     Running unittests src/lib.rs (target/host-dev/deps/cookie_jar-e4277b94bc4de7e4)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/fetch_metadata-3ac7bd0e787d1e71)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/http_cache-78898cb3556d061a)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/mime_sniff-ebe0cae1f728da4b)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/public_suffix-743ef7875cb085b9)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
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
reasons:
```
386-
387-running 26 tests
388-test host_resolver_system_task::tests::errors ... ok
389:test host_resolver_system_task::tests::canonical_name ... FAILED
390-test protocol::tests::a_chunk_of_no_body - should panic ... ok
391-test protocol::tests::a_chunk_past_the_length - should panic ... ok
392-test protocol::tests::a_last_chunk_short_of_the_length - should panic ... ok
393-test protocol::tests::a_message_longer_than_one_frame_crosses ... ok
394-test protocol::tests::an_empty_chunk_before_the_last - should panic ... ok
395-test protocol::tests::a_body_far_larger_than_one_chunk_round_trips ... ok
396-test host_resolver_system_task::tests::literals_and_localhost ... ok
397-test protocol::tests::privacy_and_priority_refusals ... ok
398-test protocol::tests::refusals ... ok
399-test protocol::tests::round_trips ... ok
400-test protocol::tests::tls_refusals ... ok
401-test proxy::tests::bypass_rules ... ok
402-test proxy::tests::per_scheme_and_case_fallback ... ok
403-test proxy::tests::socks_and_refusals ... ok
404-test proxy::tests::targets_and_patterns ... ok
405-test proxy_auth::tests::a_cached_realm_restarts_without_asking ... ok
406-test proxy_auth::tests::a_connect_cause_decides_the_controller ... ok
407-test proxy_auth::tests::a_cancelled_prompt ... ok
408-test proxy_auth::tests::an_uncredentialed_send_carries_nothing ... ok
409-test proxy_auth::tests::rejection_and_an_unsupported_scheme ... ok
410-test proxy_auth::tests::the_person_answers_and_the_cache_serves_the_next_send ... ok
411-test tls_sessions::tests::a_learnt_session_is_offered_once_to_its_key ... ok
412-test tls_sessions::tests::statements_of_the_process_are_refused_where_malformed ... ok
413-test proxy_auth::tests::the_thirty_second_restart_fails ... ok
414-
415:failures:
416-
417----- host_resolver_system_task::tests::canonical_name stdout ----
418-
419:thread 'host_resolver_system_task::tests::canonical_name' (84073) panicked at net/src/host_resolver_system_task.rs:350:9:
420-assertion `left == right` failed
421-  left: None
422- right: Some("127.0.0.1")
423-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
424-
425-
426:failures:
427-    host_resolver_system_task::tests::canonical_name
428-
429:test result: FAILED. 25 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
430-
431:error: test failed, to rerun pass `-p apiclient-net --lib`
432-     Running ../../testing/native/net_process_ends.rs (target/host-dev/deps/net_process_ends-a494f7f527848640)
433-@PROCESS {"role":"network","zone_pid":28383,"pids":[28384]}
434-@PROCESS {"role":"network","zone_pid":28383,"pids":[28392]}
435-@PROCESS {"role":"network","zone_pid":28383,"pids":[28393]}
436-@PROCESS {"role":"network","zone_pid":28383,"pids":[28395]}
437-net_process_ends: every row holds
438-     Running unittests src/main.rs (target/host-dev/deps/apiclient_net_process-b4a097b9b486b658)
439-
440-running 4 tests
441-test url_loader::tests::reply_maps_the_protocol_and_keeps_field_order ... ok
442-test tests::a_write_after_the_zone_ended_is_the_end ... ok
443-test url_loader::tests::a_refusal_names_the_zone_reason ... ok
444-test url_loader::tests::request_info_carries_the_zone_fields ... ok
445-
446-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
447-
448-     Running ../../testing/native/net_process_connect_errors.rs (target/host-dev/deps/net_process_connect_errors-07a1cd315af113da)
449-@PROCESS {"role":"network","zone_pid":28397,"pids":[28398]}
450-@PROCESS {"role":"network","zone_pid":28397,"pids":[28399]}
451-net_process_connect_errors: every row holds
452-     Running ../../testing/native/net_process_proxy_auth.rs (target/host-dev/deps/net_process_proxy_auth-2eaf93ef9cd3b472)
453-[host] @PROXY_AUTHORIZATION {"url":"https://example.test/","proxy":"http://127.0.0.1:49214","identity":"person"}
454-[host] @PROXY_AUTHORIZATION {"url":"https://example.test/","proxy":"http://127.0.0.1:49214","identity":"cache"}
455-@PROCESS {"role":"network","zone_pid":28400,"pids":[28401]}
456-[host] @PROXY_AUTHORIZATION {"url":"https://example.test/b","proxy":"http://127.0.0.1:49214","identity":"cache"}
--
4113-
4114-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4115-
4116:error: 1 target failed:
4117-    `-p apiclient-net --lib`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 10
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 4.16s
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
exit: 2
seconds: 113
```
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling public_suffix v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling getrandom v0.4.3
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling idna_adapter v1.2.2
   Compiling ghash v0.6.0
   Compiling poly1305 v0.9.1
   Compiling aes v0.9.4
   Compiling ctr v0.10.1
   Compiling chacha20 v0.10.2
   Compiling apiclient-net-stack v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_stack)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling chacha20poly1305 v0.11.0
   Compiling aes-gcm v0.11.1
   Compiling idna v1.1.0
   Compiling p384 v0.14.0
   Compiling p256 v0.14.0
   Compiling p521 v0.14.0
   Compiling base64 v0.22.1
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
warning: use of deprecated function `libc::mach_task_self`: Use the `mach2` crate instead
  --> net_stack/src/base/message_loop/message_pump_kqueue.rs:90:38
   |
90 |             mach_port_mod_refs(libc::mach_task_self(), self.0, MACH_PORT_RIGHT_RECEIVE, -1)
   |                                      ^^^^^^^^^^^^^^
   |
   = note: `#[warn(deprecated)]` on by default

warning: use of deprecated function `libc::mach_task_self`: Use the `mach2` crate instead
   --> net_stack/src/base/message_loop/message_pump_kqueue.rs:244:38
    |
244 |             mach_port_allocate(libc::mach_task_self(), MACH_PORT_RIGHT_RECEIVE, &mut port)
    |                                      ^^^^^^^^^^^^^^

warning: field `wakeup_buffer` is never read
   --> net_stack/src/base/message_loop/message_pump_kqueue.rs:196:5
    |
191 | pub struct MessagePumpKqueue {
    |            ----------------- field in this struct
...
196 |     wakeup_buffer: Box<UnsafeCell<MachMsgEmptyRcv>>,
    |     ^^^^^^^^^^^^^
    |
    = note: `#[warn(dead_code)]` (part of `#[warn(unused)]`) on by default

warning: `apiclient-net-stack` (lib) generated 3 warnings
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1m 31s
[native-host] cargo build --locked --profile host-dev -p apiclient-net --example net_send_replay (target /Users/runner/work/APIClient/APIClient/engine/.work/cargo-host-e0a03bccf22d7879cab5f3dffa6589dd, locked with its copies)
warning: use of deprecated function `libc::mach_task_self`: Use the `mach2` crate instead
  --> net_stack/src/base/message_loop/message_pump_kqueue.rs:90:38
   |
90 |             mach_port_mod_refs(libc::mach_task_self(), self.0, MACH_PORT_RIGHT_RECEIVE, -1)
   |                                      ^^^^^^^^^^^^^^
   |
   = note: `#[warn(deprecated)]` on by default

warning: use of deprecated function `libc::mach_task_self`: Use the `mach2` crate instead
   --> net_stack/src/base/message_loop/message_pump_kqueue.rs:244:38
    |
244 |             mach_port_allocate(libc::mach_task_self(), MACH_PORT_RIGHT_RECEIVE, &mut port)
    |                                      ^^^^^^^^^^^^^^

warning: field `wakeup_buffer` is never read
   --> net_stack/src/base/message_loop/message_pump_kqueue.rs:196:5
    |
191 | pub struct MessagePumpKqueue {
    |            ----------------- field in this struct
...
196 |     wakeup_buffer: Box<UnsafeCell<MachMsgEmptyRcv>>,
    |     ^^^^^^^^^^^^^
    |
    = note: `#[warn(dead_code)]` (part of `#[warn(unused)]`) on by default

warning: `apiclient-net-stack` (lib) generated 3 warnings
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.30s
sandbox control	exec Code(126)	idle Code(0)
  CONTROL FAILED: Chrome sent no request to the endpoint
```
reasons:
```
142-   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
143-    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.30s
144-sandbox control	exec Code(126)	idle Code(0)
145:  CONTROL FAILED: Chrome sent no request to the endpoint
```

red steps: 3
