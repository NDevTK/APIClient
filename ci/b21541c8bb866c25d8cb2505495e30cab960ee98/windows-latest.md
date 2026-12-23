# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: b21541c8bb866c25d8cb2505495e30cab960ee98
run: https://github.com/NDevTK/APIClient/actions/runs/51447172128 attempt 1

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
exit: 0
seconds: 222
```
    Checking idna v1.1.0
    Checking cranelift-entity v0.138.0
    Checking poly1305 v0.9.1
    Checking chacha20 v0.10.2
    Checking ctr v0.10.1
    Checking aes v0.9.4
    Checking fnv v1.0.7
   Compiling shlex v2.0.1
    Checking hashbrown v0.16.1
    Checking allocator-api2 v0.2.22
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling find-msvc-tools v0.1.16
    Checking bumpalo v3.20.4
    Checking aes-gcm v0.11.1
    Checking gimli v0.33.0
    Checking chacha20poly1305 v0.11.0
   Compiling cc v1.12.0
    Checking cranelift-bforest v0.138.0
    Checking postcard v1.2.0
    Checking p384 v0.14.0
    Checking p521 v0.14.0
    Checking p256 v0.14.0
    Checking rustc-hash v2.1.3
    Checking base64 v0.22.1
    Checking arbitrary v1.5.0
    Checking regalloc2 v0.15.3
   Compiling wasmtime v51.0.0
    Checking cranelift-control v0.138.0
    Checking winapi-util v0.1.11
    Checking semver v1.0.28
    Checking wasmparser v0.263.0
    Checking termcolor v1.4.1
   Compiling async-trait v0.1.92
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
    Checking leb128fmt v0.1.0
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
    Checking wasm-encoder v0.263.0
    Checking wasmprinter v0.263.0
    Checking object v0.40.0
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
    Checking either v1.19.0
    Checking wasmtime-internal-component-util v51.0.0
   Compiling cfg_aliases v0.2.2
   Compiling winit v0.30.12
    Checking wasmtime-environ v51.0.0
    Checking itertools v0.14.0
   Compiling ref-cast v1.0.27
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
    Checking itoa v1.0.19
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling ref-cast-impl v1.0.27
    Checking pin-project-lite v0.2.18
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
    Checking tracing-core v0.1.36
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
    Checking once_cell v1.21.4
    Checking tracing v0.1.44
    Checking windows-targets v0.52.6
    Checking raw-window-handle v0.6.2
    Checking percent-encoding v2.3.2
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
    Checking form_urlencoded v1.2.3
    Checking windows-sys v0.52.0
    Checking dpi v0.1.2
    Checking smol_str v0.2.2
    Checking unicode-segmentation v1.13.3
    Checking cursor-icon v1.2.0
    Checking url v2.5.8
    Checking softbuffer v0.4.8
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3m 41s
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 9
```
    Checking typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Checking windows-sys v0.61.2
    Checking generic-array v0.14.7
    Checking block-buffer v0.10.4
    Checking crypto-common v0.1.7
    Checking digest v0.10.7
    Checking sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 8.25s
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 1222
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

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s

all doctests ran in 0.89s; merged doctests compilation took 0.75s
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

error: 2 targets failed:
    `-p apiclient-host --bin apiclient-host`
    `-p apiclient-zone --lib`
```
ran:
```
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_check-bb44634b8cc36ea9.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_compositor-699b972bd1c8ab72.exe)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_engine-e511c560b62763b2.exe)
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
     Running unittests src\bin\compile-engine.rs (target\host-dev\deps\compile_engine-250320e8cce36642.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-632be7ec1bc86aeb.exe)
engine_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_host-9475edc11faf1660.exe)
test result: FAILED. 186 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
     Running tests\engine_role.rs (target\host-dev\deps\engine_role-5fe4433a345d4ed3.exe)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-b4990ae39ae8cac4.exe)
test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-f56e39ffd0abcb68.exe)
net_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_net_process-5fff6bc11d1ad96d.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\..\testing\native\net_process_connect_errors.rs (target\host-dev\deps\net_process_connect_errors-244f4f8fd3bc9dac.exe)
net_process_connect_errors: every row holds
     Running ..\..\testing\native\net_process_dns.rs (target\host-dev\deps\net_process_dns-21731c79efe863bf.exe)
     Running ..\..\testing\native\net_process_proxy_auth.rs (target\host-dev\deps\net_process_proxy_auth-7ee4ad3da9b6f540.exe)
net_process_proxy_auth: every row holds
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net_stack-7203f22f018bfb1a.exe)
test result: ok. 3485 passed; 0 failed; 26 ignored; 0 measured; 0 filtered out; finished in 2.15s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-feabd544ed9a5680.exe)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-f3490d025f92f6c3.exe)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-3053ee1b3e00d77f.exe)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_zone-5529a061a048ffe9.exe)
test result: FAILED. 80 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.66s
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
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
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
432-test ui::tests::a_viewer_is_stated_what_changed_and_drew_what_it_was_stated ... ok
433-test web_test::tests::observed_report_lines_only ... ok
434-test wire_body::tests::a_message_is_written_as_its_encoder_writes_it ... ok
435:test shipped_engine::tests::a_compiled_module_runs_only_with_the_digest_the_host_was_built_with ... FAILED
436-test process_singleton::tests::a_start_takes_what_a_finishing_host_lets_go_of ... ok
437-
438:failures:
439-
440----- shipped_engine::tests::a_compiled_module_runs_only_with_the_digest_the_host_was_built_with stdout ----
441-
442:thread 'shipped_engine::tests::a_compiled_module_runs_only_with_the_digest_the_host_was_built_with' (7068) panicked at src\shipped_engine.rs:72:47:
443-a code file: Os { code: 32, kind: Uncategorized, message: "The process cannot access the file because it is being used by another process." }
444-
445-
446:failures:
447-    shipped_engine::tests::a_compiled_module_runs_only_with_the_digest_the_host_was_built_with
448-
449:test result: FAILED. 186 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
450-
451:error: test failed, to rerun pass `-p apiclient-host --bin apiclient-host`
452-     Running tests\engine_role.rs (target\host-dev\deps\engine_role-5fe4433a345d4ed3.exe)
453-
454-running 1 test
455-test the_engine_role_starts_seals_and_ends ... ok
456-
457-test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
458-
459-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-b4990ae39ae8cac4.exe)
460-
461-running 28 tests
462-test dns_socket_protocol::tests::messages_round_trip ... ok
463-test host_resolver_system_task::tests::address_info ... ok
464-test dns_socket_protocol::tests::a_dishonest_process_is_refused ... ok
465-test protocol::tests::a_chunk_of_no_body - should panic ... ok
466-test host_resolver_system_task::tests::errors ... ok
467-test protocol::tests::a_chunk_past_the_length - should panic ... ok
468-test protocol::tests::a_last_chunk_short_of_the_length - should panic ... ok
469-test protocol::tests::an_empty_chunk_before_the_last - should panic ... ok
470-test protocol::tests::a_message_longer_than_one_frame_crosses ... ok
471-test protocol::tests::privacy_and_priority_refusals ... ok
472-test protocol::tests::refusals ... ok
473-test protocol::tests::a_body_far_larger_than_one_chunk_round_trips ... ok
474-test protocol::tests::round_trips ... ok
475-test protocol::tests::tls_refusals ... ok
476-test proxy::tests::bypass_rules ... ok
--
4116-test record_store::tests::a_released_store_writes_no_file ... ok
4117-test record_store::tests::a_split_keeps_what_stands_around_the_identifier ... ok
4118-test record_store::tests::a_split_divides_a_guess_and_is_undone ... ok
4119:test record_store::tests::a_state_write_is_of_the_page_the_zone_loaded ... FAILED
4120-test record_store::tests::a_torn_last_line_is_cut_off ... ok
4121-test record_store::tests::a_tie_between_two_addresses_keeps_the_first_told ... ok
4122-test record_store::tests::an_operation_is_an_endpoint ... ok
4123-test record_store::tests::an_exchange_is_beside_the_records ... ok
4124-test record_store::tests::another_partitions_file_is_refused - should panic ... ok
4125-test record_store::tests::an_unknown_address_is_its_source_s ... ok
4126-test record_store::tests::counts_add_once_per_rise ... ok
4127-test record_store::tests::entry_spelling_is_the_header ... ok
4128-test record_store::tests::finding_spelling_is_the_header ... ok
4129-test record_store::tests::entries_fill_the_entry_rows ... ok
4130-test record_store::tests::gaps_sum_their_reporters ... ok
4131-test record_store::tests::findings_fill_the_findings_rows ... ok
4132-test record_store::tests::a_file_is_bounded_by_its_identities ... ok
4133-test record_store::tests::parked_searches_stand_until_solved ... ok
4134-test record_store::tests::identities_reach_the_partition_only ... ok
4135-test record_store::tests::statements_outside_the_grammar_are_refused ... ok
4136-test record_store::tests::take_spelling_is_the_header ... ok
4137-test record_store::tests::spellings_are_disjoint ... ok
4138-test record_store::tests::records_fill_the_api_rows ... ok
4139-test request_referrer::tests::origin_header ... ok
4140-test request_referrer::tests::referrer_by_policy ... ok
4141-test sent_body::tests::a_form_states_its_entries ... ok
4142-test sent_body::tests::bytes_that_are_no_text_stay_bytes ... ok
4143-test sent_body::tests::json_is_read_whatever_its_type_says ... ok
4144-test record_store::tests::the_product_outlives_the_session ... ok
--
4156-test sent_body::tests::nesting_costs_no_stack ... ok
4157-test egress_policy::tests::no_stated_fact_widens_what_leaves ... ok
4158-
4159:failures:
4160-
4161----- record_store::tests::a_state_write_is_of_the_page_the_zone_loaded stdout ----
4162-
4163:thread 'record_store::tests::a_state_write_is_of_the_page_the_zone_loaded' (5848) panicked at zone\src\record_store.rs:1643:9:
4164-assertion `left == right` failed
4165-  left: [Refusal { line: "{\"missing\":[{\"kind\":\"state\",\"name\":\"localStorage[\\\"k\\\"]\"}],\"reached\":1,\"search\":\"over\",\"sink\":\"innerHTML\",\"source\":\"localStorage[\\\"k\\\"]\",\"tried\":1,\"why\":\"forced\"}", reason: "no `attackerRoute`" }]
4166- right: []
4167-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
4168-
4169-
4170:failures:
4171-    record_store::tests::a_state_write_is_of_the_page_the_zone_loaded
4172-
4173:test result: FAILED. 80 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.66s
4174-
4175:error: test failed, to rerun pass `-p apiclient-zone --lib`
4176-     Running unittests src\lib.rs (target\host-dev\deps\cookie_jar-e93e2dba79c44bf6.exe)
4177-
4178-running 3 tests
4179-test parse::tests::dates ... ok
4180-test view_tests::document_view_round_trips ... ok
4181-test chrome_rows::chrome_155_rows ... ok
4182-
4183-test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4184-
4185-     Running unittests src\lib.rs (target\host-dev\deps\fetch_metadata-73c7b77d5425748f.exe)
4186-
4187-running 2 tests
4188-test chrome_rows::chrome_155_rows ... ok
4189-test chrome_rows::controls ... ok
4190-
4191-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4192-
4193-     Running unittests src\lib.rs (target\host-dev\deps\http_cache-87cc355157a28cfb.exe)
4194-
4195-running 10 tests
4196-test date::tests::three_forms ... ok
4197-test fields::tests::coalescing ... ok
4198-test freshness::tests::chromium_lifetimes ... ok
4199-test tests::fresh_is_answered_and_stale_is_validated ... ok
4200-test tests::invalidation_dooms_the_writer ... ok
--
4321-
4322-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4323-
4324:error: 2 targets failed:
4325-    `-p apiclient-host --bin apiclient-host`
4326-    `-p apiclient-zone --lib`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 1
seconds: 20
```
   Compiling typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 11.68s
     Running `target\host-dev\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=10013", Some(Ended(Code(0))), "ok")	"ok"	holds
engine role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("0|5", Code(0))	0	holds
lockdown token: a file Users may read	("5", Code(0))	"0"	holds
win32k lockdown: user32.dll does not load	("1114", Code(0))	("0", Code(0))	holds
alternate desktop	("sbox_alternate_desktop_0x8B4|sbox_alternate_desktop_0x8B4", Code(0))	"Default"	holds
untrusted integrity: a write to an object labelled low	("5", "0")	"0"	holds
lockdown default DACL: a new object grants the logon session nothing	"0"	0	REFUSED
handle closer: handles the program started with	"[0, 0, 0]"	("[0, 1, 0]", "[87, 0, 5]")	REFUSED
component filter: a transaction manager	("5", "5")	0	holds
DLL search: a file beside the program	"193,2"	193	holds
job memory limit: the network role commits 5 GiB	"1455"	("0", 0)	holds
job memory limit: the room the zone reads in an engine process	1099511242752	18446744073709551615	holds
mitigation: legacy extension points	('1', '1')	'0'	holds
mitigation: fonts not the system's	('1', '1')	'0'	holds
mitigation: images on a remote share	('1', '1')	'0'	holds
mitigation: images labelled low	('1', '1')	'0'	holds
mitigation: images Microsoft did not sign	('1', '1')	'0'	holds
mitigation: file system control calls	('1', '1')	'0'	holds
mitigation: indirect branch prediction	('1', '1')	'0'	holds
mitigation: strict handle checks	('1', '1')	'0'	holds
mitigation: dynamic code	('1', '1')	'0'	holds
AppContainer: a file granted to the network role's package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
low-privilege AppContainer: a file granted to every app package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```
ran:
```
     Running `target\host-dev\examples\sandbox_probe.exe`
```
reasons:
```
38-AppContainer: a file granted to the network role's package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
39-low-privilege AppContainer: a file granted to every app package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
40-pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
41:error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```

## wire
command: bash -c chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
  && node ../testing/wire_native.mjs --chrome "$chrome" - D:\a\_temp/cft
exit: 0
seconds: 124
```
   Compiling hmac v0.13.0
   Compiling inout v0.2.6
   Compiling version_check v0.9.5
   Compiling base16ct v1.0.0
   Compiling sec1 v0.8.1
   Compiling generic-array v0.14.7
   Compiling hkdf v0.13.0
   Compiling utf_types v1.0.0
   Compiling zerofrom-derive v0.1.8
   Compiling yoke-derive v0.8.4
   Compiling zerovec-derive v0.11.7
   Compiling zerofrom v0.1.8
   Compiling displaydoc v0.2.7
   Compiling yoke v0.8.4
   Compiling litemap v0.8.3
   Compiling writeable v0.6.4
   Compiling zerovec v0.11.9
   Compiling elliptic-curve v0.14.3
   Compiling zerotrie v0.2.5
   Compiling primefield v0.14.0
   Compiling tinystr v0.8.5
   Compiling potential_utf v0.1.6
   Compiling icu_locale_core v2.4.0
   Compiling utf8_iter v1.1.0
   Compiling cipher v0.5.2
   Compiling universal-hash v0.6.1
   Compiling icu_normalizer_data v2.3.0
   Compiling icu_properties_data v2.3.0
   Compiling icu_collections v2.3.0
   Compiling wnaf v0.14.1
   Compiling rfc6979 v0.6.0
   Compiling signature v3.0.0
   Compiling icu_provider v2.4.0
   Compiling ecdsa v0.17.0
   Compiling primeorder v0.14.0
   Compiling sha2 v0.11.3
   Compiling smallvec v1.16.6
   Compiling icu_properties v2.3.0
   Compiling icu_normalizer v2.3.0
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling libc v0.2.191
   Compiling windows-link v0.2.1
   Compiling getrandom v0.4.3
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling windows-sys v0.61.2
   Compiling ghash v0.6.0
   Compiling digest v0.10.7
   Compiling idna_adapter v1.2.2
   Compiling ctr v0.10.1
   Compiling aes v0.9.4
   Compiling chacha20 v0.10.2
   Compiling poly1305 v0.9.1
   Compiling cpufeatures v0.2.17
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling apiclient-net-stack v0.0.0 (D:\a\APIClient\APIClient\host\net_stack)
   Compiling aes-gcm v0.11.1
   Compiling chacha20poly1305 v0.11.0
   Compiling sha2 v0.10.9
   Compiling idna v1.1.0
   Compiling p256 v0.14.0
   Compiling p384 v0.14.0
   Compiling p521 v0.14.0
   Compiling base64 v0.22.1
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1m 46s
[native-host] cargo build --locked --profile host-dev -p apiclient-net --example net_send_replay (target D:\a\APIClient\APIClient\engine\.work\cargo-host-f3c960598a5e9037c4cf8e4aa06c0181, locked with its copies)
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.20s
sandbox control	exec Terminated(-1073741790)	idle Code(0)
Chrome's first request came 2337 ms after its launch
@PROCESS {"role":"network","zone_pid":8928,"pids":[8256]}
reply	200	h2	2
reply	200	h2	2
connections: A 2 (1 without a request) B 1 (0 without a request); requests: A 2 B 2
0 differences: 0 caused by a managed Chrome policy, 0 not
```

red steps: 2
