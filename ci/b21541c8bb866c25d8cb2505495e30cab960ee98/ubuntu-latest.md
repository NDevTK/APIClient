# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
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
host: x86_64-unknown-linux-gnu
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
exit: 0
seconds: 159
```
    Checking p256 v0.14.0
    Checking rustc-hash v2.1.3
    Checking arbitrary v1.5.0
   Compiling zerocopy v0.8.66
    Checking base64 v0.22.1
    Checking cranelift-control v0.138.0
    Checking regalloc2 v0.15.3
   Compiling wasmtime v51.0.0
    Checking semver v1.0.28
    Checking wasmparser v0.263.0
   Compiling async-trait v0.1.92
   Compiling x11-dl v2.21.0
   Compiling tiny-xlib v0.2.5
   Compiling ahash v0.8.15
   Compiling mime_sniff v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/mime_sniff)
    Checking leb128fmt v0.1.0
   Compiling apiclient-view v0.0.0 (/home/runner/work/APIClient/APIClient/host/view)
   Compiling smithay-client-toolkit v0.19.2
    Checking termcolor v1.4.1
    Checking wasmprinter v0.263.0
    Checking wasm-encoder v0.263.0
    Checking object v0.40.0
   Compiling apiclient-engine v0.0.0 (/home/runner/work/APIClient/APIClient/host/engine)
    Checking wasmtime-internal-component-util v51.0.0
    Checking either v1.19.0
   Compiling cfg_aliases v0.2.2
   Compiling winit v0.30.12
    Checking wasmtime-environ v51.0.0
    Checking percent-encoding v2.3.2
    Checking linux-raw-sys v0.4.15
    Checking itertools v0.14.0
    Checking wayland-protocols v0.32.13
    Checking polling v3.11.0
    Checking pin-project-lite v0.2.18
   Compiling apiclient-zone v0.0.0 (/home/runner/work/APIClient/APIClient/host/zone)
   Compiling ref-cast v1.0.27
    Checking itoa v1.0.19
    Checking tracing-core v0.1.36
    Checking slab v0.4.12
    Checking as-raw-xcb-connection v1.0.1
    Checking calloop v0.13.0
    Checking tracing v0.1.44
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking memfd v0.6.6
    Checking gethostname v1.1.0
   Compiling ref-cast-impl v1.0.27
    Checking memmap2 v0.9.12
   Compiling apiclient-compositor v0.0.0 (/home/runner/work/APIClient/APIClient/host/compositor)
   Compiling apiclient-window v0.0.0 (/home/runner/work/APIClient/APIClient/host/window)
    Checking x11rb-protocol v0.13.2
    Checking xkeysym v0.2.1
   Compiling http_cache v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling cookie_jar v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling fetch_metadata v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
    Checking xcursor v0.3.11
    Checking cursor-icon v1.2.0
    Checking wayland-csd-frame v0.3.0
    Checking wayland-cursor v0.31.14
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Checking x11rb v0.13.2
    Checking wayland-protocols-wlr v0.3.12
    Checking calloop-wayland-source v0.3.0
    Checking ctor v0.10.1
   Compiling apiclient-net-process v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_process)
    Checking raw-window-handle v0.6.2
    Checking bytemuck v1.25.2
    Checking xkbcommon-dl v0.4.2
    Checking wayland-protocols-plasma v0.3.12
    Checking form_urlencoded v1.2.3
    Checking dpi v0.1.2
    Checking smol_str v0.2.2
    Checking fastrand v2.5.0
    Checking softbuffer v0.4.8
    Checking url v2.5.8
   Compiling apiclient-host v0.0.0 (/home/runner/work/APIClient/APIClient/host)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2m 38s
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 0
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.65s
```

## apparmor profile
command: sudo bash sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/host/target/host-dev/** /home/runner/work/APIClient/APIClient/engine/host/out/native-drivers/*
exit: 0
seconds: 0
```
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 733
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

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

all doctests ran in 0.26s; merged doctests compilation took 0.23s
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
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_check-e725440324991979)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_compositor-dbbd13c7edecf1a2)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_engine-4762d958e27e7d62)
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
     Running unittests src/bin/compile-engine.rs (target/host-dev/deps/compile_engine-d3a27c676db168d8)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-4f322e0ffa9dbf86)
engine_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_host-214e783021540955)
test result: ok. 187 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
     Running tests/engine_role.rs (target/host-dev/deps/engine_role-900c33afbc94407a)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net-101575a1abf471e8)
test result: ok. 38 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running ../../testing/native/net_process_ends.rs (target/host-dev/deps/net_process_ends-76983846fbf2a84b)
net_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_net_process-adda93c3d499cfd4)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/net_process_connect_errors.rs (target/host-dev/deps/net_process_connect_errors-37b7ff87bb88c135)
net_process_connect_errors: every row holds
     Running ../../testing/native/net_process_dns.rs (target/host-dev/deps/net_process_dns-450f733f56fdd767)
     Running ../../testing/native/net_process_proxy_auth.rs (target/host-dev/deps/net_process_proxy_auth-0d6b8b32166085e5)
net_process_proxy_auth: every row holds
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net_stack-be8161097490f07c)
test result: ok. 3505 passed; 0 failed; 26 ignored; 0 measured; 0 filtered out; finished in 2.59s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_sandbox-6473c6dd9b1f81d7)
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.04s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_view-9628deacce6b9e36)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_window-7b272b53ec933fce)
test result: ok. 5 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_zone-02b3efd7ba1e8f91)
test result: FAILED. 80 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.35s
     Running unittests src/lib.rs (target/host-dev/deps/cookie_jar-2f1958f872e76129)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/fetch_metadata-115915bcdff6b8e5)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/http_cache-91b0d1c2092a25d9)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/mime_sniff-75f73f229b563525)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/public_suffix-c251efdd9ac0a5e9)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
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
4181-test record_store::tests::a_released_store_writes_no_file ... ok
4182-test record_store::tests::a_split_keeps_what_stands_around_the_identifier ... ok
4183-test record_store::tests::a_split_divides_a_guess_and_is_undone ... ok
4184:test record_store::tests::a_state_write_is_of_the_page_the_zone_loaded ... FAILED
4185-test record_store::tests::a_torn_last_line_is_cut_off ... ok
4186-test record_store::tests::a_tie_between_two_addresses_keeps_the_first_told ... ok
4187-test record_store::tests::an_exchange_is_beside_the_records ... ok
4188-test record_store::tests::an_operation_is_an_endpoint ... ok
4189-test record_store::tests::an_unknown_address_is_its_source_s ... ok
4190-test record_store::tests::counts_add_once_per_rise ... ok
4191-test record_store::tests::another_partitions_file_is_refused - should panic ... ok
4192-test record_store::tests::entries_fill_the_entry_rows ... ok
4193-test record_store::tests::entry_spelling_is_the_header ... ok
4194-test record_store::tests::finding_spelling_is_the_header ... ok
4195-test record_store::tests::findings_fill_the_findings_rows ... ok
4196-test record_store::tests::gaps_sum_their_reporters ... ok
4197-test record_store::tests::identities_reach_the_partition_only ... ok
4198-test record_store::tests::parked_searches_stand_until_solved ... ok
4199-test record_store::tests::spellings_are_disjoint ... ok
4200-test record_store::tests::statements_outside_the_grammar_are_refused ... ok
4201-test record_store::tests::take_spelling_is_the_header ... ok
4202-test record_store::tests::records_fill_the_api_rows ... ok
4203-test record_store::tests::the_product_outlives_the_session ... ok
4204-test request_referrer::tests::origin_header ... ok
4205-test request_referrer::tests::referrer_by_policy ... ok
4206-test sent_body::tests::a_form_states_its_entries ... ok
4207-test sent_body::tests::bytes_that_are_no_text_stay_bytes ... ok
4208-test sent_body::tests::json_is_read_whatever_its_type_says ... ok
4209-test record_store::tests::the_profile_size_spans_unread_partitions ... ok
--
4221-test sent_body::tests::nesting_costs_no_stack ... ok
4222-test egress_policy::tests::no_stated_fact_widens_what_leaves ... ok
4223-
4224:failures:
4225-
4226----- record_store::tests::a_state_write_is_of_the_page_the_zone_loaded stdout ----
4227-
4228:thread 'record_store::tests::a_state_write_is_of_the_page_the_zone_loaded' (17973) panicked at zone/src/record_store.rs:1643:9:
4229-assertion `left == right` failed
4230-  left: [Refusal { line: "{\"missing\":[{\"kind\":\"state\",\"name\":\"localStorage[\\\"k\\\"]\"}],\"reached\":1,\"search\":\"over\",\"sink\":\"innerHTML\",\"source\":\"localStorage[\\\"k\\\"]\",\"tried\":1,\"why\":\"forced\"}", reason: "no `attackerRoute`" }]
4231- right: []
4232-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
4233-
4234-
4235:failures:
4236-    record_store::tests::a_state_write_is_of_the_page_the_zone_loaded
4237-
4238:test result: FAILED. 80 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.35s
4239-
4240:error: test failed, to rerun pass `-p apiclient-zone --lib`
4241-     Running unittests src/lib.rs (target/host-dev/deps/cookie_jar-2f1958f872e76129)
4242-
4243-running 3 tests
4244-test parse::tests::dates ... ok
4245-test view_tests::document_view_round_trips ... ok
4246-test chrome_rows::chrome_155_rows ... ok
4247-
4248-test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4249-
4250-     Running unittests src/lib.rs (target/host-dev/deps/fetch_metadata-115915bcdff6b8e5)
4251-
4252-running 2 tests
4253-test chrome_rows::controls ... ok
4254-test chrome_rows::chrome_155_rows ... ok
4255-
4256-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4257-
4258-     Running unittests src/lib.rs (target/host-dev/deps/http_cache-91b0d1c2092a25d9)
4259-
4260-running 10 tests
4261-test date::tests::three_forms ... ok
4262-test fields::tests::coalescing ... ok
4263-test freshness::tests::chromium_lifetimes ... ok
4264-test tests::fresh_is_answered_and_stale_is_validated ... ok
4265-test tests::invalidation_dooms_the_writer ... ok
--
4386-
4387-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4388-
4389:error: 1 target failed:
4390-    `-p apiclient-zone --lib`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 11
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.59s
     Running `target/host-dev/examples/sandbox_probe`
landlock ABI	Some(8)
no_new_privs	Exit(1)	Exit(0)	holds
seccomp-bpf allowlist	Signal(31)	Exit(0)	holds
seccomp-bpf argument rule	Signal(31)	Exit(0)	holds
landlock filesystem	Exit(13)	Exit(0)	holds
landlock TCP connect	Exit(13)	Exit(0)	holds
landlock signal scope	Exit(1)	Exit(0)	holds
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=1", Some(Ended(Code(0))), "ok")	"ok"	holds
engine role sealed: exec	Terminated(31)	Code(0)	holds
network role sealed: exec	Terminated(31)	Code(0)	holds
namespaces: pid 2 under an init, uid 0 mapped, no capabilities	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=101 tcp=13 capeff=0"	holds
network namespace	("pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0", "pid=2 uid=0 open_before=0 open_after=0 udp=101 tcp=13 capeff=0")	0	holds
empty root	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=101 tcp=13 capeff=0"	holds
init reports the program's exit	Code(0)	Code(0)	holds
init reports the program's signal	Terminated(6)	Code(0)	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
```
ran:
```
     Running `target/host-dev/examples/sandbox_probe`
```

## wire
command: bash -c chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
  && node ../testing/wire_native.mjs --chrome "$chrome" - /home/runner/work/_temp/cft
exit: 0
seconds: 78
```
   Compiling group v0.14.0
   Compiling der v0.8.3
   Compiling crypto-common v0.2.2
   Compiling block-buffer v0.12.1
   Compiling crypto-bigint v0.7.11
   Compiling digest v0.11.3
   Compiling synstructure v0.14.0
   Compiling hmac v0.13.0
   Compiling inout v0.2.6
   Compiling cfg-if v1.0.5
   Compiling base16ct v1.0.0
   Compiling sec1 v0.8.1
   Compiling hkdf v0.13.0
   Compiling utf_types v1.0.0
   Compiling writeable v0.6.4
   Compiling zerofrom-derive v0.1.8
   Compiling yoke-derive v0.8.4
   Compiling zerovec-derive v0.11.7
   Compiling zerofrom v0.1.8
   Compiling displaydoc v0.2.7
   Compiling yoke v0.8.4
   Compiling litemap v0.8.3
   Compiling elliptic-curve v0.14.3
   Compiling zerovec v0.11.9
   Compiling zerotrie v0.2.5
   Compiling primefield v0.14.0
   Compiling utf8_iter v1.1.0
   Compiling cipher v0.5.2
   Compiling universal-hash v0.6.1
   Compiling tinystr v0.8.5
   Compiling potential_utf v0.1.6
   Compiling icu_normalizer_data v2.3.0
   Compiling icu_properties_data v2.3.0
   Compiling icu_locale_core v2.4.0
   Compiling icu_collections v2.3.0
   Compiling wnaf v0.14.1
   Compiling rfc6979 v0.6.0
   Compiling signature v3.0.0
   Compiling libc v0.2.191
   Compiling ecdsa v0.17.0
   Compiling primeorder v0.14.0
   Compiling sha2 v0.11.3
   Compiling smallvec v1.16.6
   Compiling icu_provider v2.4.0
   Compiling icu_normalizer v2.3.0
   Compiling icu_properties v2.3.0
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling public_suffix v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling getrandom v0.4.3
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling ghash v0.6.0
   Compiling chacha20 v0.10.2
   Compiling idna_adapter v1.2.2
   Compiling ctr v0.10.1
   Compiling aes v0.9.4
   Compiling poly1305 v0.9.1
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-net-stack v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_stack)
   Compiling chacha20poly1305 v0.11.0
   Compiling idna v1.1.0
   Compiling aes-gcm v0.11.1
   Compiling p384 v0.14.0
   Compiling p256 v0.14.0
   Compiling p521 v0.14.0
   Compiling base64 v0.22.1
   Compiling apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
   Compiling apiclient-net-process v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_process)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 59.86s
[native-host] cargo build --locked --profile host-dev -p apiclient-net --example net_send_replay (target /home/runner/work/APIClient/APIClient/engine/.work/cargo-host-a90721a3b031e0e1c8bfc34ece79b660, locked with its copies)
   Compiling apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.51s
sandbox control	exec Terminated(31)	idle Code(0)
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
Chrome's first request came 1415 ms after its launch
@PROCESS {"role":"network","zone_pid":20014,"pids":[20016,20017]}
reply	200	h2	2
reply	200	h2	2
connections: A 4 (3 without a request) B 1 (0 without a request); requests: A 2 B 2
0 differences: 0 caused by a managed Chrome policy, 0 not
```

red steps: 1
