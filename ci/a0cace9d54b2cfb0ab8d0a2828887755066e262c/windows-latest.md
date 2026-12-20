# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: a0cace9d54b2cfb0ab8d0a2828887755066e262c
run: https://github.com/NDevTK/APIClient/actions/runs/50680185931 attempt 1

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
seconds: 5
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --all-targets -- -D warnings
exit: 101
seconds: 173
```
    Checking memchr v2.8.3
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling rayon-core v1.13.0
    Checking cobs v0.3.0
    Checking ghash v0.6.0
    Checking idna v1.1.0
    Checking cranelift-entity v0.138.0
    Checking poly1305 v0.9.1
    Checking chacha20 v0.10.2
    Checking aes v0.9.4
    Checking ctr v0.10.1
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
    Checking hashbrown v0.16.1
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Checking fnv v1.0.7
    Checking allocator-api2 v0.2.22
    Checking aes-gcm v0.11.1
    Checking cranelift-bforest v0.138.0
    Checking bumpalo v3.20.4
    Checking gimli v0.33.0
    Checking chacha20poly1305 v0.11.0
    Checking postcard v1.2.0
    Checking p384 v0.14.0
    Checking p521 v0.14.0
    Checking p256 v0.14.0
   Compiling shlex v2.0.1
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking arbitrary v1.5.0
    Checking rustc-hash v2.1.3
    Checking base64 v0.22.1
   Compiling find-msvc-tools v0.1.16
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
    Checking wasmtime-internal-component-util v51.0.0
    Checking either v1.19.0
    Checking wasmtime-environ v51.0.0
    Checking itoa v1.0.19
   Compiling ref-cast v1.0.27
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
    Checking pin-project-lite v0.2.18
    Checking tracing-core v0.1.36
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
    Checking tracing v0.1.44
    Checking windows-targets v0.52.6
    Checking rayon v1.12.0
error: useless conversion to the same type: `usize`
   --> net\src\host_resolver_system_task.rs:122:15
    |
122 |     let len = usize::try_from(ai.ai_addrlen).expect("a sockaddr's length fits usize");
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: consider removing `usize::try_from()`
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#useless_conversion
    = note: `-D clippy::useless-conversion` implied by `-D warnings`
    = help: to override `-D warnings` add `#[allow(clippy::useless_conversion)]`

error: could not compile `apiclient-net` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
380-    Checking tracing v0.1.44
381-    Checking windows-targets v0.52.6
382-    Checking rayon v1.12.0
383:error: useless conversion to the same type: `usize`
384-   --> net\src\host_resolver_system_task.rs:122:15
385-    |
386-122 |     let len = usize::try_from(ai.ai_addrlen).expect("a sockaddr's length fits usize");
387-    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
388-    |
389-    = help: consider removing `usize::try_from()`
390-    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#useless_conversion
391-    = note: `-D clippy::useless-conversion` implied by `-D warnings`
392-    = help: to override `-D warnings` add `#[allow(clippy::useless_conversion)]`
393-
394:error: could not compile `apiclient-net` (lib) due to 1 previous error
395-warning: build failed, waiting for other jobs to finish...
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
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
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 6.98s
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 1018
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
test net_stack\src\quiche\http2\decoder\decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBuffer<'a>::advance_cursor (line 61) - compile fail ... ok
test net_stack\src\quiche\http2\decoder\decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBufferSubset<'a,'b>::new (line 167) - compile fail ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s

all doctests ran in 0.84s; merged doctests compilation took 0.72s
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
    `-p apiclient-net --lib`
    `-p apiclient-net-stack --lib`
```
ran:
```
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_check-bb44634b8cc36ea9.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_compositor-699b972bd1c8ab72.exe)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_engine-e6f9801226ac60c9.exe)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.38s
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-4300e08be7fd9dce.exe)
engine_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_host-9a3c1c34c09bf71a.exe)
test result: ok. 98 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running tests\engine_role.rs (target\host-dev\deps\engine_role-538015d37caf7d0a.exe)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-61b8a07b01dd48dd.exe)
test result: FAILED. 24 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-13cb52302048989d.exe)
net_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_net_process-9d785063b040311d.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\..\testing\native\net_process_connect_errors.rs (target\host-dev\deps\net_process_connect_errors-a0c076034e61260d.exe)
net_process_connect_errors: every row holds
     Running ..\..\testing\native\net_process_proxy_auth.rs (target\host-dev\deps\net_process_proxy_auth-089749104e20b521.exe)
net_process_proxy_auth: every row holds
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net_stack-579615b34e658ff2.exe)
test result: FAILED. 3336 passed; 1 failed; 26 ignored; 0 measured; 0 filtered out; finished in 2.19s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-8c29a7153ad04f69.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-f3490d025f92f6c3.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-58af504608011358.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_zone-5bc5f04065be58ff.exe)
test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.50s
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
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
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
339-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-61b8a07b01dd48dd.exe)
340-
341-running 26 tests
342:test host_resolver_system_task::tests::errors ... FAILED
343:test host_resolver_system_task::tests::canonical_name ... FAILED
344-test protocol::tests::a_chunk_past_the_length - should panic ... ok
345-test protocol::tests::a_chunk_of_no_body - should panic ... ok
346-test protocol::tests::a_last_chunk_short_of_the_length - should panic ... ok
347-test protocol::tests::an_empty_chunk_before_the_last - should panic ... ok
348-test protocol::tests::a_message_longer_than_one_frame_crosses ... ok
349-test protocol::tests::a_body_far_larger_than_one_chunk_round_trips ... ok
350-test protocol::tests::privacy_and_priority_refusals ... ok
351-test protocol::tests::refusals ... ok
352-test protocol::tests::round_trips ... ok
353-test protocol::tests::tls_refusals ... ok
354-test proxy::tests::bypass_rules ... ok
355-test proxy::tests::socks_and_refusals ... ok
356-test proxy::tests::per_scheme_and_case_fallback ... ok
357-test proxy::tests::targets_and_patterns ... ok
358-test proxy_auth::tests::a_cached_realm_restarts_without_asking ... ok
359-test proxy_auth::tests::a_cancelled_prompt ... ok
360-test proxy_auth::tests::a_connect_cause_decides_the_controller ... ok
361-test proxy_auth::tests::the_person_answers_and_the_cache_serves_the_next_send ... ok
362-test proxy_auth::tests::rejection_and_an_unsupported_scheme ... ok
363-test proxy_auth::tests::an_uncredentialed_send_carries_nothing ... ok
364-test host_resolver_system_task::tests::literals_and_localhost ... ok
365-test tls_sessions::tests::a_learnt_session_is_offered_once_to_its_key ... ok
366-test tls_sessions::tests::statements_of_the_process_are_refused_where_malformed ... ok
367-test proxy_auth::tests::the_thirty_second_restart_fails ... ok
368-
369:failures:
370-
371----- host_resolver_system_task::tests::errors stdout ----
372-
373:thread 'host_resolver_system_task::tests::errors' (716) panicked at net\src\host_resolver_system_task.rs:306:9:
374-assertion `left == right` failed
375-  left: (-137, 10093)
376- right: (-137, 10047)
377-
378----- host_resolver_system_task::tests::canonical_name stdout ----
379-
380:thread 'host_resolver_system_task::tests::canonical_name' (5568) panicked at net\src\host_resolver_system_task.rs:326:14:
381-a literal resolves
382-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
383-
384-
385:failures:
386-    host_resolver_system_task::tests::canonical_name
387-    host_resolver_system_task::tests::errors
388-
389:test result: FAILED. 24 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
390-
391:error: test failed, to rerun pass `-p apiclient-net --lib`
392-     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-13cb52302048989d.exe)
393-@PROCESS {"role":"network","zone_pid":6148,"pids":[6584]}
394-@PROCESS {"role":"network","zone_pid":6148,"pids":[8484]}
395-@PROCESS {"role":"network","zone_pid":6148,"pids":[8996]}
396-@PROCESS {"role":"network","zone_pid":6148,"pids":[8688]}
397-net_process_ends: every row holds
398-     Running unittests src\main.rs (target\host-dev\deps\apiclient_net_process-9d785063b040311d.exe)
399-
400-running 4 tests
401-test url_loader::tests::reply_maps_the_protocol_and_keeps_field_order ... ok
402-test url_loader::tests::a_refusal_names_the_zone_reason ... ok
403-test tests::a_write_after_the_zone_ended_is_the_end ... ok
404-test url_loader::tests::request_info_carries_the_zone_fields ... ok
405-
406-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
407-
408-     Running ..\..\testing\native\net_process_connect_errors.rs (target\host-dev\deps\net_process_connect_errors-a0c076034e61260d.exe)
409-@PROCESS {"role":"network","zone_pid":5412,"pids":[4424]}
410-@PROCESS {"role":"network","zone_pid":5412,"pids":[7432]}
411-net_process_connect_errors: every row holds
412-     Running ..\..\testing\native\net_process_proxy_auth.rs (target\host-dev\deps\net_process_proxy_auth-089749104e20b521.exe)
413-[host] @PROXY_AUTHORIZATION {"url":"https://example.test/","proxy":"http://127.0.0.1:56257","identity":"person"}
414-[host] @PROXY_AUTHORIZATION {"url":"https://example.test/","proxy":"http://127.0.0.1:56257","identity":"cache"}
415-@PROCESS {"role":"network","zone_pid":8300,"pids":[3408]}
416-[host] @PROXY_AUTHORIZATION {"url":"https://example.test/b","proxy":"http://127.0.0.1:56257","identity":"cache"}
--
3689-test url::url_canon_host_unittest::forbidden_host_code_point ... ok
3690-test url::url_canon_host_unittest::host ... ok
3691-test url::url_canon_host_unittest::host_space_at_feature_default ... ok
3692:test url::gurl_unittest::wpt_urltestdata ... FAILED
3693-test url::url_canon_host_unittest::idn_empty_and_encode_limit ... ok
3694-test url::url_canon_host_unittest::idn_long_ace_label_is_unbuilt - should panic ... ok
3695-test url::url_canon_host_unittest::ill_formed_utf8_host ... ok
3696-test url::url_canon_host_unittest::idn_to_ascii_cases ... ok
3697-test url::url_canon_host_unittest::non_special_host_ipv6_address ... ok
3698-test url::url_canon_host_unittest::opaque_host ... ok
3699-test url::url_canon_host_unittest::special_host_puncutation_char ... ok
3700-test url::url_canon_ip_unittest::ip_empty ... ok
3701-test url::url_canon_ip_unittest::ipv4 ... ok
3702-test url::url_canon_ip_unittest::ipv6 ... ok
3703-test url::url_canon_ip_unittest::ipv6_embedded_ipv4_trailing_dot ... ok
3704-test url::url_canon_unittest::canonicalize_file_system_url_cases ... ok
3705-test url::url_canon_unittest::canonicalize_file_url_cases ... ok
3706-test url::url_canon_unittest::canonicalize_mailto_url_cases ... ok
3707-test url::url_canon_unittest::canonicalize_non_special_url_cases ... ok
3708-test url::url_canon_unittest::canonicalize_non_special_url_output_parsed ... ok
3709-test url::url_canon_unittest::canonicalize_path_url_cases ... ok
3710-test url::url_canon_unittest::canonicalize_path_url_path_cases ... ok
3711-test url::url_canon_unittest::canonicalize_standard_url_cases ... ok
3712-test url::url_canon_unittest::default_port_for_scheme_cases ... ok
3713-test url::url_canon_unittest::do_append_utf8 ... ok
3714-test url::url_canon_unittest::find_windows_drive_letter_cases ... ok
3715-test url::url_canon_unittest::do_append_utf8_invalid - should panic ... ok
3716-test url::url_canon_unittest::non_special_resolve_relative_url ... ok
3717-test url::url_canon_unittest::non_special_path ... ok
--
3783-test vectors::wycheproof_x25519 ... ignored, needs NET_STACK_VECTORS; testing/net_stack_vectors.sh
3784-test third_party::zstd::decompress::zstd_decompress_test::sequences_corrupt ... ok
3785-
3786:failures:
3787-
3788----- url::gurl_unittest::wpt_urltestdata stdout ----
3789-
3790:thread 'url::gurl_unittest::wpt_urltestdata' (2836) panicked at net_stack\src\url\gurl_unittest.rs:170:13:
3791-assertion `left == right` failed: href of Parsing: <a:	 foo.com> against <http://example.org/foo/bar>
3792-  left: "a: foo.com"
3793- right: "file:///A:/%20foo.com"
3794-
3795-
3796:failures:
3797-    url::gurl_unittest::wpt_urltestdata
3798-
3799:test result: FAILED. 3336 passed; 1 failed; 26 ignored; 0 measured; 0 filtered out; finished in 2.19s
3800-
3801:error: test failed, to rerun pass `-p apiclient-net-stack --lib`
3802-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-8c29a7153ad04f69.exe)
3803-
3804-running 4 tests
3805-test frame::tests::an_oversized_length_is_refused_before_its_payload ... ok
3806-test frame::tests::frames_split_anywhere_arrive_whole_and_in_order ... ok
3807-test frame::tests::the_stream_is_handed_out_drained ... ok
3808-test frame::tests::a_stream_ending_inside_a_frame_is_refused ... ok
3809-
3810-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
3811-
3812-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-f3490d025f92f6c3.exe)
3813-
3814-running 4 tests
3815-test surface::tests::an_attacker_root_colours_every_provenance ... ok
3816-test identity::tests::kinds_are_the_header ... ok
3817-test identity::tests::lines ... ok
3818-test surface::tests::changes_since_a_revision ... ok
3819-
3820-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
3821-
3822-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-58af504608011358.exe)
3823-
3824-running 0 tests
3825-
3826-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
--
4019-
4020-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
4021-
4022:error: 2 targets failed:
4023-    `-p apiclient-net --lib`
4024-    `-p apiclient-net-stack --lib`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 15
```
   Compiling typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 9.57s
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
alternate desktop	("sbox_alternate_desktop_0x1EB4|sbox_alternate_desktop_0x1EB4", Code(0))	"Default"	holds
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
seconds: 1
```
../testing/ci/chrome_for_testing.sh: line 16: unzip: command not found
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 3
