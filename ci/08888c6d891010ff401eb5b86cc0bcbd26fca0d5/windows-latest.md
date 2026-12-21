# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 08888c6d891010ff401eb5b86cc0bcbd26fca0d5
run: https://github.com/NDevTK/APIClient/actions/runs/50894650135 attempt 1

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
seconds: 4
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --all-targets -- -D warnings
exit: 101
seconds: 148
```
    Checking p256 v0.14.0
    Checking p521 v0.14.0
    Checking p384 v0.14.0
    Checking base64 v0.22.1
   Compiling find-msvc-tools v0.1.16
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling shlex v2.0.1
    Checking rustc-hash v2.1.3
    Checking arbitrary v1.5.0
    Checking regalloc2 v0.15.3
   Compiling cc v1.12.0
    Checking cranelift-control v0.138.0
    Checking winapi-util v0.1.11
    Checking semver v1.0.28
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
    Checking wasmparser v0.263.0
    Checking termcolor v1.4.1
   Compiling wasmtime v51.0.0
   Compiling cfg_aliases v0.2.2
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
   Compiling winit v0.30.12
    Checking wasmprinter v0.263.0
    Checking object v0.40.0
   Compiling async-trait v0.1.92
    Checking either v1.19.0
    Checking wasmtime-internal-component-util v51.0.0
    Checking wasmtime-environ v51.0.0
    Checking itoa v1.0.19
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling ref-cast v1.0.27
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
    Checking tracing-core v0.1.36
    Checking pin-project-lite v0.2.18
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
    Checking tracing v0.1.44
    Checking windows-targets v0.52.6
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking raw-window-handle v0.6.2
    Checking once_cell v1.21.4
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking windows-sys v0.52.0
    Checking dpi v0.1.2
    Checking unicode-segmentation v1.13.3
    Checking cursor-icon v1.2.0
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
    Checking smol_str v0.2.2
    Checking url v2.5.8
    Checking softbuffer v0.4.8
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
error: very complex type used. Consider factoring parts into `type` definitions
   --> net_stack\src\socket\tcp_socket_win.rs:473:10
    |
473 |       ) -> (
    |  __________^
474 | |         Rc<TcpSocketWin>,
475 | |         Rc<RefCell<Vec<(Option<NetError>, bool)>>>,
476 | |         TcpStream,
477 | |     ) {
    | |_____^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#type_complexity
    = note: `-D clippy::type-complexity` implied by `-D warnings`
    = help: to override `-D warnings` add `#[allow(clippy::type_complexity)]`

error: could not compile `apiclient-net-stack` (lib test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
398-    Checking sfv v0.16.1
399-    Checking cranelift-native v0.138.0
400-    Checking cranelift-frontend v0.138.0
401:error: very complex type used. Consider factoring parts into `type` definitions
402-   --> net_stack\src\socket\tcp_socket_win.rs:473:10
403-    |
404-473 |       ) -> (
405-    |  __________^
406-474 | |         Rc<TcpSocketWin>,
407-475 | |         Rc<RefCell<Vec<(Option<NetError>, bool)>>>,
408-476 | |         TcpStream,
409-477 | |     ) {
410-    | |_____^
411-    |
412-    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#type_complexity
413-    = note: `-D clippy::type-complexity` implied by `-D warnings`
414-    = help: to override `-D warnings` add `#[allow(clippy::type_complexity)]`
415-
416:error: could not compile `apiclient-net-stack` (lib test) due to 1 previous error
417-warning: build failed, waiting for other jobs to finish...
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 5
```
    Checking typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Checking windows-sys v0.61.2
    Checking generic-array v0.14.7
    Checking crypto-common v0.1.7
    Checking block-buffer v0.10.4
    Checking digest v0.10.7
    Checking sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 4.64s
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 679
```

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_net

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_net_stack

running 1 test
test net_stack\src\quiche\http2\decoder\decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBufferSubset (line 148) ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s


running 2 tests
test net_stack\src\quiche\http2\decoder\decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBufferSubset<'a,'b>::new (line 167) - compile fail ... ok
test net_stack\src\quiche\http2\decoder\decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBuffer<'a>::advance_cursor (line 61) - compile fail ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s

all doctests ran in 0.62s; merged doctests compilation took 0.54s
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
    `-p apiclient-net-stack --lib`
```
ran:
```
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_check-bb44634b8cc36ea9.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_compositor-699b972bd1c8ab72.exe)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_engine-e6f9801226ac60c9.exe)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.18s
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-4300e08be7fd9dce.exe)
engine_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_host-9a3c1c34c09bf71a.exe)
test result: ok. 98 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running tests\engine_role.rs (target\host-dev\deps\engine_role-538015d37caf7d0a.exe)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-61b8a07b01dd48dd.exe)
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-13cb52302048989d.exe)
net_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_net_process-9d785063b040311d.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\..\testing\native\net_process_connect_errors.rs (target\host-dev\deps\net_process_connect_errors-a0c076034e61260d.exe)
net_process_connect_errors: every row holds
     Running ..\..\testing\native\net_process_proxy_auth.rs (target\host-dev\deps\net_process_proxy_auth-089749104e20b521.exe)
net_process_proxy_auth: every row holds
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net_stack-579615b34e658ff2.exe)
test result: FAILED. 3373 passed; 6 failed; 26 ignored; 0 measured; 0 filtered out; finished in 1.20s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-8c29a7153ad04f69.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-f3490d025f92f6c3.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-58af504608011358.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_zone-5bc5f04065be58ff.exe)
test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s
     Running unittests src\lib.rs (target\host-dev\deps\cookie_jar-e93e2dba79c44bf6.exe)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\fetch_metadata-73c7b77d5425748f.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\http_cache-87cc355157a28cfb.exe)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\mime_sniff-296579ef3269a9fb.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\public_suffix-4398f1a53d595816.exe)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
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
1169-test dns::serial_worker_unittest::delay_followup_completion ... ok
1170-test dns::serial_worker_unittest::delete_during_followup ... ok
1171-test dns::serial_worker_unittest::delete_during_work ... ok
1172:test dns::serial_worker_unittest::external_work_request_resets_retry_state ... FAILED
1173:test dns::serial_worker_unittest::multiple_failure_exponential_backoff ... FAILED
1174-test dns::serial_worker_unittest::retrigger_during_followup ... ok
1175-test dns::serial_worker_unittest::retrigger_during_run ... ok
1176:test dns::serial_worker_unittest::retry_and_then_succeed ... FAILED
1177:test dns::serial_worker_unittest::run_work_multiple_times ... FAILED
1178:test dns::serial_worker_unittest::trigger_three_times_before_run ... FAILED
1179:test dns::serial_worker_unittest::trigger_two_times_before_run ... FAILED
1180-test filter::brotli_source_stream_unittest::decode_brotli_one_block_async ... ok
1181-test filter::brotli_source_stream_unittest::decode_brotli_one_block_sync ... ok
1182-test filter::brotli_source_stream_unittest::decode_brotli_two_block_sync ... ok
1183-test filter::brotli_source_stream_unittest::decode_corrupted_data ... ok
1184-test filter::brotli_source_stream_unittest::decode_empty_data ... ok
1185-test filter::brotli_source_stream_unittest::decode_missing_data ... ok
1186-test crypto::rsa::rsa_test::verify ... ok
1187-test filter::brotli_source_stream_unittest::decode_with_small_buffer_async ... ok
1188-test filter::brotli_source_stream_unittest::decode_with_small_buffer_sync ... ok
1189-test filter::brotli_source_stream_unittest::decode_with_one_byte_buffer ... ok
1190-test filter::brotli_source_stream_unittest::ignore_extra_data ... ok
1191-test filter::brotli_source_stream_unittest::ignore_extra_data_in_different_read ... ok
1192-test filter::brotli_source_stream_unittest::ignore_extra_data_in_one_read ... ok
1193-test filter::brotli_source_stream_unittest::with_dictionary ... ok
1194-test filter::filter_source_stream_unittest::filter_chaining::r#async ... ok
1195-test filter::filter_source_stream_unittest::filter_chaining::sync ... ok
1196-test filter::filter_source_stream_unittest::filter_data_output_no_data::r#async ... ok
1197-test filter::filter_source_stream_unittest::filter_data_output_no_data::sync ... ok
1198-test filter::filter_source_stream_unittest::filter_data_output_space::r#async ... ok
1199-test filter::filter_source_stream_unittest::filter_data_output_space::sync ... ok
1200-test filter::filter_source_stream_unittest::create_decoding_source_stream_chains ... ok
1201-test filter::filter_source_stream_unittest::filter_data_return_data::r#async ... ok
1202-test filter::filter_source_stream_unittest::filter_data_return_data::sync ... ok
1203-test filter::filter_source_stream_unittest::filter_data_return_error::r#async ... ok
1204-test filter::filter_source_stream_unittest::filter_data_return_error::sync ... ok
--
3804-test vectors::wycheproof_x25519 ... ignored, needs NET_STACK_VECTORS; testing/net_stack_vectors.sh
3805-test third_party::zstd::decompress::zstd_decompress_test::sequences_corrupt ... ok
3806-
3807:failures:
3808-
3809----- dns::serial_worker_unittest::external_work_request_resets_retry_state stdout ----
3810-
3811:thread 'dns::serial_worker_unittest::external_work_request_resets_retry_state' (1160) panicked at net_stack\src\test\task_environment.rs:48:13:
3812-RunLoop::Run waits with no task and no pool task to end its wait
3813-
3814----- dns::serial_worker_unittest::multiple_failure_exponential_backoff stdout ----
3815-
3816:thread 'dns::serial_worker_unittest::multiple_failure_exponential_backoff' (3740) panicked at net_stack\src\test\task_environment.rs:48:13:
3817-RunLoop::Run waits with no task and no pool task to end its wait
3818-
3819----- dns::serial_worker_unittest::retry_and_then_succeed stdout ----
3820-
3821:thread 'dns::serial_worker_unittest::retry_and_then_succeed' (8268) panicked at net_stack\src\test\task_environment.rs:48:13:
3822-RunLoop::Run waits with no task and no pool task to end its wait
3823-
3824----- dns::serial_worker_unittest::run_work_multiple_times stdout ----
3825-
3826:thread 'dns::serial_worker_unittest::run_work_multiple_times' (1740) panicked at net_stack\src\test\task_environment.rs:48:13:
3827-RunLoop::Run waits with no task and no pool task to end its wait
3828-
3829----- dns::serial_worker_unittest::trigger_three_times_before_run stdout ----
3830-
3831:thread 'dns::serial_worker_unittest::trigger_three_times_before_run' (4372) panicked at net_stack\src\test\task_environment.rs:48:13:
3832-RunLoop::Run waits with no task and no pool task to end its wait
3833-
3834----- dns::serial_worker_unittest::trigger_two_times_before_run stdout ----
3835-
3836:thread 'dns::serial_worker_unittest::trigger_two_times_before_run' (3388) panicked at net_stack\src\test\task_environment.rs:48:13:
3837-RunLoop::Run waits with no task and no pool task to end its wait
3838-
3839-
3840:failures:
3841-    dns::serial_worker_unittest::external_work_request_resets_retry_state
3842-    dns::serial_worker_unittest::multiple_failure_exponential_backoff
3843-    dns::serial_worker_unittest::retry_and_then_succeed
3844-    dns::serial_worker_unittest::run_work_multiple_times
3845-    dns::serial_worker_unittest::trigger_three_times_before_run
3846-    dns::serial_worker_unittest::trigger_two_times_before_run
3847-
3848:test result: FAILED. 3373 passed; 6 failed; 26 ignored; 0 measured; 0 filtered out; finished in 1.20s
3849-
3850:error: test failed, to rerun pass `-p apiclient-net-stack --lib`
3851-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-8c29a7153ad04f69.exe)
3852-
3853-running 4 tests
3854-test frame::tests::an_oversized_length_is_refused_before_its_payload ... ok
3855-test frame::tests::frames_split_anywhere_arrive_whole_and_in_order ... ok
3856-test frame::tests::the_stream_is_handed_out_drained ... ok
3857-test frame::tests::a_stream_ending_inside_a_frame_is_refused ... ok
3858-
3859-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
3860-
3861-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-f3490d025f92f6c3.exe)
3862-
3863-running 4 tests
3864-test identity::tests::kinds_are_the_header ... ok
3865-test identity::tests::lines ... ok
3866-test surface::tests::an_attacker_root_colours_every_provenance ... ok
3867-test surface::tests::changes_since_a_revision ... ok
3868-
3869-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
3870-
3871-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-58af504608011358.exe)
3872-
3873-running 0 tests
3874-
3875-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
--
4068-
4069-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4070-
4071:error: 1 target failed:
4072-    `-p apiclient-net-stack --lib`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 12
```
   Compiling typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 6.79s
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
alternate desktop	("sbox_alternate_desktop_0x2308|sbox_alternate_desktop_0x2308", Code(0))	"Default"	holds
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
exit: 0
seconds: 72
```
   Compiling synstructure v0.14.0
   Compiling hmac v0.13.0
   Compiling inout v0.2.6
   Compiling base16ct v1.0.0
   Compiling version_check v0.9.5
   Compiling sec1 v0.8.1
   Compiling generic-array v0.14.7
   Compiling zerofrom-derive v0.1.8
   Compiling yoke-derive v0.8.4
   Compiling zerovec-derive v0.11.7
   Compiling displaydoc v0.2.7
   Compiling zerofrom v0.1.8
   Compiling yoke v0.8.4
   Compiling hkdf v0.13.0
   Compiling writeable v0.6.4
   Compiling litemap v0.8.3
   Compiling utf_types v1.0.0
   Compiling zerovec v0.11.9
   Compiling zerotrie v0.2.5
   Compiling utf8_iter v1.1.0
   Compiling elliptic-curve v0.14.3
   Compiling tinystr v0.8.5
   Compiling potential_utf v0.1.6
   Compiling icu_locale_core v2.4.0
   Compiling primefield v0.14.0
   Compiling cipher v0.5.2
   Compiling universal-hash v0.6.1
   Compiling icu_properties_data v2.3.0
   Compiling icu_normalizer_data v2.3.0
   Compiling wnaf v0.14.1
   Compiling icu_collections v2.3.0
   Compiling rfc6979 v0.6.0
   Compiling signature v3.0.0
   Compiling ecdsa v0.17.0
   Compiling icu_provider v2.4.0
   Compiling primeorder v0.14.0
   Compiling sha2 v0.11.3
   Compiling smallvec v1.16.6
   Compiling icu_properties v2.3.0
   Compiling icu_normalizer v2.3.0
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
   Compiling libc v0.2.191
   Compiling windows-link v0.2.1
   Compiling getrandom v0.4.3
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling windows-sys v0.61.2
   Compiling ghash v0.6.0
   Compiling digest v0.10.7
   Compiling idna_adapter v1.2.2
   Compiling chacha20 v0.10.2
   Compiling aes v0.9.4
   Compiling ctr v0.10.1
   Compiling poly1305 v0.9.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling apiclient-net-stack v0.0.0 (D:\a\APIClient\APIClient\host\net_stack)
   Compiling cpufeatures v0.2.17
   Compiling sha2 v0.10.9
   Compiling aes-gcm v0.11.1
   Compiling chacha20poly1305 v0.11.0
   Compiling idna v1.1.0
   Compiling p384 v0.14.0
   Compiling p256 v0.14.0
   Compiling p521 v0.14.0
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling base64 v0.22.1
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 58.78s
[native-host] cargo build --locked --profile host-dev -p apiclient-net --example net_send_replay (target D:\a\APIClient\APIClient\engine\.work\cargo-host-f3c960598a5e9037c4cf8e4aa06c0181, locked with its copies)
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.70s
sandbox control	exec Terminated(-1073741790)	idle Code(0)
@PROCESS {"role":"network","zone_pid":7804,"pids":[4320]}
reply	200	h2	2
reply	200	h2	2
connections: A 3 (2 without a request) B 1 (0 without a request); requests: A 2 B 2
0 differences: 0 caused by a managed Chrome policy, 0 not
```

red steps: 2
