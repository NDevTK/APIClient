# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: fc1f8f6e70f19c2e632a89cf9097fe6570d30f95
run: https://github.com/NDevTK/APIClient/actions/runs/50906633595 attempt 1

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
seconds: 190
```
    Checking cranelift-entity v0.138.0
    Checking poly1305 v0.9.1
    Checking chacha20 v0.10.2
    Checking ctr v0.10.1
    Checking aes v0.9.4
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
    Checking hashbrown v0.16.1
    Checking allocator-api2 v0.2.22
    Checking fnv v1.0.7
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Checking aes-gcm v0.11.1
    Checking bumpalo v3.20.4
    Checking gimli v0.33.0
    Checking chacha20poly1305 v0.11.0
    Checking cranelift-bforest v0.138.0
    Checking postcard v1.2.0
    Checking p521 v0.14.0
    Checking p256 v0.14.0
    Checking p384 v0.14.0
   Compiling shlex v2.0.1
    Checking base64 v0.22.1
    Checking arbitrary v1.5.0
    Checking rustc-hash v2.1.3
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling find-msvc-tools v0.1.16
    Checking regalloc2 v0.15.3
   Compiling cc v1.12.0
    Checking cranelift-control v0.138.0
    Checking winapi-util v0.1.11
    Checking semver v1.0.28
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
    Checking wasmparser v0.263.0
    Checking termcolor v1.4.1
   Compiling wasmtime v51.0.0
    Checking leb128fmt v0.1.0
   Compiling cfg_aliases v0.2.2
   Compiling winit v0.30.12
    Checking wasm-encoder v0.263.0
    Checking wasmprinter v0.263.0
    Checking object v0.40.0
   Compiling async-trait v0.1.92
    Checking wasmtime-internal-component-util v51.0.0
    Checking either v1.19.0
    Checking wasmtime-environ v51.0.0
    Checking itoa v1.0.19
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling ref-cast v1.0.27
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
    Checking tracing-core v0.1.36
    Checking pin-project-lite v0.2.18
    Checking tracing v0.1.44
    Checking windows-targets v0.52.6
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking percent-encoding v2.3.2
    Checking once_cell v1.21.4
    Checking raw-window-handle v0.6.2
    Checking form_urlencoded v1.2.3
    Checking windows-sys v0.52.0
    Checking dpi v0.1.2
    Checking unicode-segmentation v1.13.3
    Checking smol_str v0.2.2
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
    Checking cursor-icon v1.2.0
    Checking url v2.5.8
    Checking softbuffer v0.4.8
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3m 09s
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 101
seconds: 7
```
    Checking typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Checking windows-sys v0.61.2
    Checking generic-array v0.14.7
    Checking crypto-common v0.1.7
    Checking block-buffer v0.10.4
    Checking digest v0.10.7
    Checking sha2 v0.10.9
error: unused return value of `std::os::windows::io::IntoRawHandle::into_raw_handle` that must be used
    --> sandbox\..\..\testing\native\sandbox_probe.rs:1183:17
     |
1183 |                 f.into_raw_handle();
     |                 ^^^^^^^^^^^^^^^^^^^
     |
     = note: losing the raw handle may leak resources
     = note: `-D unused-must-use` implied by `-D warnings`
     = help: to override `-D warnings` add `#[allow(unused_must_use)]`
help: use `let _ = ...` to ignore the resulting value
     |
1183 |                 let _ = f.into_raw_handle();
     |                 +++++++

error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
6-    Checking block-buffer v0.10.4
7-    Checking digest v0.10.7
8-    Checking sha2 v0.10.9
9:error: unused return value of `std::os::windows::io::IntoRawHandle::into_raw_handle` that must be used
10-    --> sandbox\..\..\testing\native\sandbox_probe.rs:1183:17
11-     |
12-1183 |                 f.into_raw_handle();
13-     |                 ^^^^^^^^^^^^^^^^^^^
14-     |
15-     = note: losing the raw handle may leak resources
16-     = note: `-D unused-must-use` implied by `-D warnings`
17-     = help: to override `-D warnings` add `#[allow(unused_must_use)]`
18-help: use `let _ = ...` to ignore the resulting value
19-     |
20-1183 |                 let _ = f.into_raw_handle();
21-     |                 +++++++
22-
23:error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 1 previous error
24-warning: build failed, waiting for other jobs to finish...
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 1014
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

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s

all doctests ran in 0.85s; merged doctests compilation took 0.73s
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
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_engine-77958d7ecbd129cb.exe)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-8a0d387f730a422b.exe)
engine_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_host-48ee9fc8535a5b2e.exe)
test result: ok. 98 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running tests\engine_role.rs (target\host-dev\deps\engine_role-d28f74747705f86b.exe)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-27eaf79846ca6d5d.exe)
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-ad59788ebb30a316.exe)
net_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_net_process-eb4361e25f72f7d9.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\..\testing\native\net_process_connect_errors.rs (target\host-dev\deps\net_process_connect_errors-d425801c7ed07fba.exe)
net_process_connect_errors: every row holds
     Running ..\..\testing\native\net_process_proxy_auth.rs (target\host-dev\deps\net_process_proxy_auth-df01c2cf58605d6d.exe)
net_process_proxy_auth: every row holds
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net_stack-c2c1875778bb9059.exe)
test result: FAILED. 3417 passed; 1 failed; 26 ignored; 0 measured; 0 filtered out; finished in 1.96s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-a49114456c8f4bc6.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-f3490d025f92f6c3.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-ca338d2796c0440c.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_zone-35e471b41631f1c9.exe)
test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.49s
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
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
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
553-test base::string_split::tests::bytes_split_matches_the_string_split ... ok
554-test base::string_split::tests::key_value_pairs_delimiter_in_value ... ok
555-test base::string_split::tests::key_value_pairs_empty_key_with_key_value_delimiter ... ok
556:test base::message_loop::message_pump_win::tests::delayed_run_time_bounds_the_wait ... FAILED
557-test base::string_split::tests::key_value_pairs_empty_pair ... ok
558-test base::string_split::tests::key_value_pairs_empty_string ... ok
559-test base::string_split::tests::key_value_pairs_empty_value ... ok
560-test base::string_split::tests::key_value_pairs_missing_key_value_delimiter ... ok
561-test base::string_split::tests::key_value_pairs_multiple_key_value_delimiters ... ok
562-test base::string_split::tests::key_value_pairs_only_split_at_given_separator ... ok
563-test base::string_split::tests::key_value_pairs_trailing_and_leading_pair_delimiter ... ok
564-test base::string_split::tests::key_value_pairs_trimmed_whitespace ... ok
565-test base::string_split::tests::key_value_pairs_untrimmed_whitespace ... ok
566-test base::string_split::tests::split_string_basics ... ok
567-test base::string_split::tests::trims_line_tabulation ... ok
568-test base::string_split::tests::using_substr_consecutive_delimiters_skipped ... ok
569-test base::string_split::tests::using_substr_keep_whitespace ... ok
570-test base::string_split::tests::using_substr_leading_delimiters_skipped ... ok
571-test base::string_split::tests::using_substr_split_want_all ... ok
572-test base::string_split::tests::using_substr_split_want_non_empty ... ok
573-test base::string_split::tests::using_substr_string_with_no_delimiter ... ok
574-test base::string_split::tests::using_substr_trailing_delimiters_skipped ... ok
575-test base::string_split::tests::using_substr_trim_whitespace ... ok
576-test base::string_tokenizer::tests::many_delims ... ok
577-test base::string_tokenizer::tests::parse_header ... ok
578-test base::string_tokenizer::tests::parse_quoted_string ... ok
579-test base::string_tokenizer::tests::parse_quoted_string_escaped_quotes ... ok
580-test base::string_tokenizer::tests::parse_quoted_string_escaped_quotes2 ... ok
581-test base::string_tokenizer::tests::parse_quoted_string_malformed ... ok
--
3843-test vectors::wycheproof_x25519 ... ignored, needs NET_STACK_VECTORS; testing/net_stack_vectors.sh
3844-test third_party::zstd::decompress::zstd_decompress_test::sequences_corrupt ... ok
3845-
3846:failures:
3847-
3848----- base::message_loop::message_pump_win::tests::delayed_run_time_bounds_the_wait stdout ----
3849-
3850:thread 'base::message_loop::message_pump_win::tests::delayed_run_time_bounds_the_wait' (6452) panicked at net_stack\src\base\message_loop\message_pump_win.rs:449:25:
3851-the wait lasted to the delayed run time
3852-
3853-
3854:failures:
3855-    base::message_loop::message_pump_win::tests::delayed_run_time_bounds_the_wait
3856-
3857:test result: FAILED. 3417 passed; 1 failed; 26 ignored; 0 measured; 0 filtered out; finished in 1.96s
3858-
3859:error: test failed, to rerun pass `-p apiclient-net-stack --lib`
3860-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-a49114456c8f4bc6.exe)
3861-
3862-running 4 tests
3863-test frame::tests::an_oversized_length_is_refused_before_its_payload ... ok
3864-test frame::tests::frames_split_anywhere_arrive_whole_and_in_order ... ok
3865-test frame::tests::a_stream_ending_inside_a_frame_is_refused ... ok
3866-test frame::tests::the_stream_is_handed_out_drained ... ok
3867-
3868-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
3869-
3870-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-f3490d025f92f6c3.exe)
3871-
3872-running 4 tests
3873-test surface::tests::an_attacker_root_colours_every_provenance ... ok
3874-test identity::tests::kinds_are_the_header ... ok
3875-test identity::tests::lines ... ok
3876-test surface::tests::changes_since_a_revision ... ok
3877-
3878-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
3879-
3880-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-ca338d2796c0440c.exe)
3881-
3882-running 0 tests
3883-
3884-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
--
4077-
4078-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4079-
4080:error: 1 target failed:
4081-    `-p apiclient-net-stack --lib`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 127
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
warning: unused return value of `into_raw_handle` that must be used
    --> sandbox\..\..\testing\native\sandbox_probe.rs:1183:17
     |
1183 |                 f.into_raw_handle();
     |                 ^^^^^^^^^^^^^^^^^^^
     |
     = note: losing the raw handle may leak resources
     = note: `#[warn(unused_must_use)]` (part of `#[warn(unused)]`) on by default
help: use `let _ = ...` to ignore the resulting value
     |
1183 |                 let _ = f.into_raw_handle();
     |                 +++++++

warning: `apiclient-sandbox` (example "sandbox_probe") generated 1 warning
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 10.43s
     Running `target\host-dev\examples\sandbox_probe.exe`
@E {"phase":"assert","cond":"panic","at":"sandbox\\..\\..\\testing\\native\\sandbox_probe.rs:1159","reason":"an event's DACL: 0"}
@E {"phase":"assert","cond":"panic","at":"sandbox\\..\\..\\testing\\native\\sandbox_probe.rs:1159","reason":"an event's DACL: 0"}
error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 0xc0000409, STATUS_STACK_BUFFER_OVERRUN)
```
ran:
```
     Running `target\host-dev\examples\sandbox_probe.exe`
```
reasons:
```
22-warning: `apiclient-sandbox` (example "sandbox_probe") generated 1 warning
23-    Finished `host-dev` profile [optimized + debuginfo] target(s) in 10.43s
24-     Running `target\host-dev\examples\sandbox_probe.exe`
25:@E {"phase":"assert","cond":"panic","at":"sandbox\\..\\..\\testing\\native\\sandbox_probe.rs:1159","reason":"an event's DACL: 0"}
26:@E {"phase":"assert","cond":"panic","at":"sandbox\\..\\..\\testing\\native\\sandbox_probe.rs:1159","reason":"an event's DACL: 0"}
27:error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 0xc0000409, STATUS_STACK_BUFFER_OVERRUN)
```

## wire
command: bash -c chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
  && node ../testing/wire_native.mjs --chrome "$chrome" - D:\a\_temp/cft
exit: 0
seconds: 111
```
   Compiling crypto-bigint v0.7.11
   Compiling synstructure v0.14.0
   Compiling hmac v0.13.0
   Compiling base16ct v1.0.0
   Compiling version_check v0.9.5
   Compiling sec1 v0.8.1
   Compiling generic-array v0.14.7
   Compiling zerofrom-derive v0.1.8
   Compiling yoke-derive v0.8.4
   Compiling zerovec-derive v0.11.7
   Compiling zerofrom v0.1.8
   Compiling displaydoc v0.2.7
   Compiling yoke v0.8.4
   Compiling hkdf v0.13.0
   Compiling litemap v0.8.3
   Compiling utf_types v1.0.0
   Compiling writeable v0.6.4
   Compiling utf8_iter v1.1.0
   Compiling zerovec v0.11.9
   Compiling zerotrie v0.2.5
   Compiling elliptic-curve v0.14.3
   Compiling primefield v0.14.0
   Compiling universal-hash v0.6.1
   Compiling tinystr v0.8.5
   Compiling potential_utf v0.1.6
   Compiling cipher v0.5.2
   Compiling icu_normalizer_data v2.3.0
   Compiling icu_locale_core v2.4.0
   Compiling icu_properties_data v2.3.0
   Compiling icu_collections v2.3.0
   Compiling wnaf v0.14.1
   Compiling rfc6979 v0.6.0
   Compiling signature v3.0.0
   Compiling ecdsa v0.17.0
   Compiling icu_provider v2.4.0
   Compiling primeorder v0.14.0
   Compiling sha2 v0.11.3
   Compiling smallvec v1.16.6
   Compiling icu_normalizer v2.3.0
   Compiling icu_properties v2.3.0
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
   Compiling windows-link v0.2.1
   Compiling getrandom v0.4.3
   Compiling libc v0.2.191
   Compiling windows-sys v0.61.2
   Compiling ghash v0.6.0
   Compiling digest v0.10.7
   Compiling idna_adapter v1.2.2
   Compiling aes v0.9.4
   Compiling chacha20 v0.10.2
   Compiling ctr v0.10.1
   Compiling poly1305 v0.9.1
   Compiling apiclient-net-stack v0.0.0 (D:\a\APIClient\APIClient\host\net_stack)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling cpufeatures v0.2.17
   Compiling sha2 v0.10.9
   Compiling aes-gcm v0.11.1
   Compiling chacha20poly1305 v0.11.0
   Compiling idna v1.1.0
   Compiling p521 v0.14.0
   Compiling p384 v0.14.0
   Compiling p256 v0.14.0
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling base64 v0.22.1
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1m 35s
[native-host] cargo build --locked --profile host-dev -p apiclient-net --example net_send_replay (target D:\a\APIClient\APIClient\engine\.work\cargo-host-f3c960598a5e9037c4cf8e4aa06c0181, locked with its copies)
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.15s
sandbox control	exec Terminated(-1073741790)	idle Code(0)
@PROCESS {"role":"network","zone_pid":3632,"pids":[1988]}
reply	200	h2	2
reply	200	h2	2
connections: A 2 (1 without a request) B 1 (0 without a request); requests: A 2 B 2
0 differences: 0 caused by a managed Chrome policy, 0 not
```

red steps: 3
