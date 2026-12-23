# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: b21541c8bb866c25d8cb2505495e30cab960ee98
run: https://github.com/NDevTK/APIClient/actions/runs/51447172128 attempt 1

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
seconds: 2
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --all-targets -- -D warnings
exit: 0
seconds: 117
```
    Checking bumpalo v3.20.4
    Checking aes-gcm v0.11.1
    Checking chacha20poly1305 v0.11.0
    Checking cranelift-bforest v0.138.0
    Checking postcard v1.2.0
    Checking p256 v0.14.0
    Checking p521 v0.14.0
    Checking p384 v0.14.0
    Checking rustc-hash v2.1.3
    Checking base64 v0.22.1
    Checking arbitrary v1.5.0
    Checking cranelift-control v0.138.0
    Checking regalloc2 v0.15.3
   Compiling wasmtime v51.0.0
   Compiling foreign-types-macros v0.2.4
    Checking semver v1.0.28
    Checking wasmparser v0.263.0
   Compiling async-trait v0.1.92
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
    Checking termcolor v1.4.1
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
    Checking wasmprinter v0.263.0
    Checking object v0.40.0
    Checking wasmtime-internal-component-util v51.0.0
   Compiling cfg_aliases v0.2.2
    Checking either v1.19.0
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling winit v0.30.12
    Checking wasmtime-environ v51.0.0
    Checking mach2 v0.6.0
    Checking cranelift-native v0.138.0
    Checking objc2-core-foundation v0.3.2
    Checking objc2 v0.5.3
    Checking cranelift-frontend v0.138.0
    Checking itertools v0.14.0
    Checking errno v0.3.15
    Checking core-foundation-sys v0.8.7
   Compiling ref-cast v1.0.27
    Checking itoa v1.0.19
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
    Checking core-foundation v0.9.4
    Checking rayon v1.12.0
    Checking block2 v0.5.1
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling ref-cast-impl v1.0.27
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
    Checking bitflags v1.3.2
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
    Checking pin-project-lite v0.2.18
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
    Checking once_cell v1.21.4
    Checking tracing-core v0.1.36
    Checking dispatch v0.2.0
    Checking foreign-types-shared v0.3.1
    Checking foreign-types v0.5.0
    Checking objc2-foundation v0.2.2
    Checking tracing v0.1.44
    Checking core-graphics-types v0.1.3
    Checking objc2-foundation v0.3.2
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
    Checking raw-window-handle v0.6.2
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking objc2-quartz-core v0.3.2
    Checking core-graphics v0.23.2
    Checking objc2-app-kit v0.2.2
    Checking objc2-core-graphics v0.3.2
    Checking dpi v0.1.2
    Checking smol_str v0.2.2
    Checking cursor-icon v1.2.0
    Checking softbuffer v0.4.8
    Checking url v2.5.8
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1m 56s
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 0
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.63s
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 524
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
test net_stack/src/quiche/http2/decoder/decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBuffer<'a>::advance_cursor (line 61) - compile fail ... ok
test net_stack/src/quiche/http2/decoder/decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBufferSubset<'a,'b>::new (line 167) - compile fail ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s

all doctests ran in 0.56s; merged doctests compilation took 0.50s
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
    `-p apiclient-zone --lib`
```
ran:
```
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_check-edc7df856e0460ab)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_compositor-ae7810eff0a36d56)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_engine-ef02a43633a0e326)
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.32s
     Running unittests src/bin/compile-engine.rs (target/host-dev/deps/compile_engine-066a4e66cb91c014)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-5aae3bd18d92d06a)
engine_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_host-074ddc17e105b656)
test result: ok. 187 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s
     Running tests/engine_role.rs (target/host-dev/deps/engine_role-457eb9975becdfe8)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net-4ef8b76f1d4fb414)
test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running ../../testing/native/net_process_ends.rs (target/host-dev/deps/net_process_ends-a494f7f527848640)
net_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_net_process-b4a097b9b486b658)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/net_process_connect_errors.rs (target/host-dev/deps/net_process_connect_errors-07a1cd315af113da)
net_process_connect_errors: every row holds
     Running ../../testing/native/net_process_dns.rs (target/host-dev/deps/net_process_dns-cb488fa8a26066c1)
     Running ../../testing/native/net_process_proxy_auth.rs (target/host-dev/deps/net_process_proxy_auth-2eaf93ef9cd3b472)
net_process_proxy_auth: every row holds
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net_stack-5be7e155bb992a13)
test result: ok. 3475 passed; 0 failed; 26 ignored; 0 measured; 0 filtered out; finished in 1.27s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_sandbox-b0e2672378579136)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_view-5421eabc39cf278e)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_window-cb58af6bbff055df)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_zone-b5c8bf19a70bb495)
test result: FAILED. 80 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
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
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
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
4108-test record_store::tests::a_file_is_bounded_by_its_identities ... ok
4109-test record_store::tests::a_tie_between_two_addresses_keeps_the_first_told ... ok
4110-test record_store::tests::a_torn_last_line_is_cut_off ... ok
4111:test record_store::tests::a_state_write_is_of_the_page_the_zone_loaded ... FAILED
4112-test record_store::tests::an_exchange_is_beside_the_records ... ok
4113-test record_store::tests::an_operation_is_an_endpoint ... ok
4114-test record_store::tests::an_unknown_address_is_its_source_s ... ok
4115-test record_store::tests::counts_add_once_per_rise ... ok
4116-test record_store::tests::another_partitions_file_is_refused - should panic ... ok
4117-test record_store::tests::entry_spelling_is_the_header ... ok
4118-test record_store::tests::entries_fill_the_entry_rows ... ok
4119-test record_store::tests::finding_spelling_is_the_header ... ok
4120-test record_store::tests::findings_fill_the_findings_rows ... ok
4121-test record_store::tests::gaps_sum_their_reporters ... ok
4122-test record_store::tests::parked_searches_stand_until_solved ... ok
4123-test record_store::tests::identities_reach_the_partition_only ... ok
4124-test record_store::tests::spellings_are_disjoint ... ok
4125-test record_store::tests::records_fill_the_api_rows ... ok
4126-test record_store::tests::take_spelling_is_the_header ... ok
4127-test record_store::tests::statements_outside_the_grammar_are_refused ... ok
4128-test record_store::tests::the_product_outlives_the_session ... ok
4129-test request_referrer::tests::origin_header ... ok
4130-test request_referrer::tests::referrer_by_policy ... ok
4131-test sent_body::tests::a_form_states_its_entries ... ok
4132-test sent_body::tests::bytes_that_are_no_text_stay_bytes ... ok
4133-test sent_body::tests::json_is_read_whatever_its_type_says ... ok
4134-test record_store::tests::the_profile_size_spans_unread_partitions ... ok
4135-test sent_body::tests::other_text_is_one_text ... ok
4136-test shape::tests::a_shape_is_the_pages_bytes_and_its_unknowns ... ok
--
4145-test sent_body::tests::nesting_costs_no_stack ... ok
4146-test egress_policy::tests::no_stated_fact_widens_what_leaves ... ok
4147-
4148:failures:
4149-
4150----- record_store::tests::a_state_write_is_of_the_page_the_zone_loaded stdout ----
4151-
4152:thread 'record_store::tests::a_state_write_is_of_the_page_the_zone_loaded' (58461) panicked at zone/src/record_store.rs:1643:9:
4153-assertion `left == right` failed
4154-  left: [Refusal { line: "{\"missing\":[{\"kind\":\"state\",\"name\":\"localStorage[\\\"k\\\"]\"}],\"reached\":1,\"search\":\"over\",\"sink\":\"innerHTML\",\"source\":\"localStorage[\\\"k\\\"]\",\"tried\":1,\"why\":\"forced\"}", reason: "no `attackerRoute`" }]
4155- right: []
4156-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
4157-
4158-
4159:failures:
4160-    record_store::tests::a_state_write_is_of_the_page_the_zone_loaded
4161-
4162:test result: FAILED. 80 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
4163-
4164:error: test failed, to rerun pass `-p apiclient-zone --lib`
4165-     Running unittests src/lib.rs (target/host-dev/deps/cookie_jar-e4277b94bc4de7e4)
4166-
4167-running 3 tests
4168-test parse::tests::dates ... ok
4169-test view_tests::document_view_round_trips ... ok
4170-test chrome_rows::chrome_155_rows ... ok
4171-
4172-test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4173-
4174-     Running unittests src/lib.rs (target/host-dev/deps/fetch_metadata-3ac7bd0e787d1e71)
4175-
4176-running 2 tests
4177-test chrome_rows::controls ... ok
4178-test chrome_rows::chrome_155_rows ... ok
4179-
4180-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4181-
4182-     Running unittests src/lib.rs (target/host-dev/deps/http_cache-78898cb3556d061a)
4183-
4184-running 10 tests
4185-test fields::tests::coalescing ... ok
4186-test date::tests::three_forms ... ok
4187-test freshness::tests::chromium_lifetimes ... ok
4188-test tests::key_format ... ok
4189-test tests::invalidation_dooms_the_writer ... ok
--
4310-
4311-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4312-
4313:error: 1 target failed:
4314-    `-p apiclient-zone --lib`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 11
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.14s
     Running `target/host-dev/examples/sandbox_probe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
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
exit: 0
seconds: 74
```
   Compiling num-traits v0.2.19
   Compiling stable_deref_trait v1.2.1
   Compiling digest v0.11.3
   Compiling ff v0.14.0
   Compiling hmac v0.13.0
   Compiling cpufeatures v0.3.1
   Compiling group v0.14.0
   Compiling synstructure v0.14.0
   Compiling crypto-bigint v0.7.11
   Compiling inout v0.2.6
   Compiling der v0.8.3
   Compiling zerofrom-derive v0.1.8
   Compiling zerofrom v0.1.8
   Compiling yoke-derive v0.8.4
   Compiling yoke v0.8.4
   Compiling zerovec-derive v0.11.7
   Compiling displaydoc v0.2.7
   Compiling base16ct v1.0.0
   Compiling cfg-if v1.0.5
   Compiling sec1 v0.8.1
   Compiling zerovec v0.11.9
   Compiling hkdf v0.13.0
   Compiling litemap v0.8.3
   Compiling tinystr v0.8.5
   Compiling utf_types v1.0.0
   Compiling writeable v0.6.4
   Compiling utf8_iter v1.1.0
   Compiling icu_locale_core v2.4.0
   Compiling potential_utf v0.1.6
   Compiling elliptic-curve v0.14.3
   Compiling zerotrie v0.2.5
   Compiling primefield v0.14.0
   Compiling cipher v0.5.2
   Compiling universal-hash v0.6.1
   Compiling icu_properties_data v2.3.0
   Compiling icu_normalizer_data v2.3.0
   Compiling icu_provider v2.4.0
   Compiling wnaf v0.14.1
   Compiling icu_collections v2.3.0
   Compiling rfc6979 v0.6.0
   Compiling signature v3.0.0
   Compiling ecdsa v0.17.0
   Compiling primeorder v0.14.0
   Compiling sha2 v0.11.3
   Compiling smallvec v1.16.6
   Compiling icu_normalizer v2.3.0
   Compiling icu_properties v2.3.0
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling public_suffix v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling getrandom v0.4.3
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling idna_adapter v1.2.2
   Compiling ghash v0.6.0
   Compiling chacha20 v0.10.2
   Compiling ctr v0.10.1
   Compiling aes v0.9.4
   Compiling poly1305 v0.9.1
   Compiling apiclient-net-stack v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_stack)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling aes-gcm v0.11.1
   Compiling chacha20poly1305 v0.11.0
   Compiling idna v1.1.0
   Compiling p256 v0.14.0
   Compiling p521 v0.14.0
   Compiling p384 v0.14.0
   Compiling base64 v0.22.1
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 52.95s
[native-host] cargo build --locked --profile host-dev -p apiclient-net --example net_send_replay (target /Users/runner/work/APIClient/APIClient/engine/.work/cargo-host-e0a03bccf22d7879cab5f3dffa6589dd, locked with its copies)
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.85s
sandbox control	exec Code(126)	idle Code(0)
Chrome's first request came 4317 ms after its launch
@PROCESS {"role":"network","zone_pid":17553,"pids":[17554]}
reply	200	h2	2
reply	200	h2	2
connections: A 4 (3 without a request) B 1 (0 without a request); requests: A 2 B 2
0 differences: 0 caused by a managed Chrome policy, 0 not
```

red steps: 1
