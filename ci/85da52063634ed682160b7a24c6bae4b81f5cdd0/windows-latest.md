# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 85da52063634ed682160b7a24c6bae4b81f5cdd0
run: https://github.com/NDevTK/APIClient/actions/runs/50904906987 attempt 1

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
seconds: 225
```
    Checking cranelift-entity v0.138.0
    Checking poly1305 v0.9.1
    Checking chacha20 v0.10.2
    Checking aes v0.9.4
    Checking ctr v0.10.1
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Checking fnv v1.0.7
    Checking hashbrown v0.16.1
    Checking allocator-api2 v0.2.22
    Checking aes-gcm v0.11.1
    Checking cranelift-bforest v0.138.0
    Checking bumpalo v3.20.4
    Checking chacha20poly1305 v0.11.0
    Checking gimli v0.33.0
    Checking postcard v1.2.0
    Checking p256 v0.14.0
    Checking p521 v0.14.0
    Checking p384 v0.14.0
    Checking arbitrary v1.5.0
   Compiling shlex v2.0.1
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking rustc-hash v2.1.3
    Checking base64 v0.22.1
   Compiling find-msvc-tools v0.1.16
    Checking regalloc2 v0.15.3
    Checking cranelift-control v0.138.0
   Compiling cc v1.12.0
    Checking winapi-util v0.1.11
    Checking semver v1.0.28
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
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
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling ref-cast v1.0.27
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
    Checking tracing-core v0.1.36
    Checking pin-project-lite v0.2.18
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
    Checking tracing v0.1.44
    Checking windows-targets v0.52.6
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking percent-encoding v2.3.2
    Checking raw-window-handle v0.6.2
    Checking once_cell v1.21.4
    Checking form_urlencoded v1.2.3
    Checking windows-sys v0.52.0
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
    Checking unicode-segmentation v1.13.3
    Checking cursor-icon v1.2.0
    Checking dpi v0.1.2
    Checking smol_str v0.2.2
    Checking url v2.5.8
    Checking softbuffer v0.4.8
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cranelift-frontend v0.138.0
    Checking cranelift-native v0.138.0
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3m 44s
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
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 7.94s
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 101
seconds: 1141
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

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s

all doctests ran in 0.91s; merged doctests compilation took 0.77s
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
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-4300e08be7fd9dce.exe)
engine_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_host-9a3c1c34c09bf71a.exe)
test result: ok. 98 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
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
test result: FAILED. 3417 passed; 1 failed; 26 ignored; 0 measured; 0 filtered out; finished in 2.36s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-8c29a7153ad04f69.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-f3490d025f92f6c3.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-58af504608011358.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_zone-5bc5f04065be58ff.exe)
test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.55s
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
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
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
554-test base::string_split::tests::key_value_pairs_empty_key_with_key_value_delimiter ... ok
555-test base::string_split::tests::key_value_pairs_delimiter_in_value ... ok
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
3850:thread 'base::message_loop::message_pump_win::tests::delayed_run_time_bounds_the_wait' (1544) panicked at net_stack\src\base\message_loop\message_pump_win.rs:449:25:
3851-the wait lasted to the delayed run time
3852-
3853-
3854:failures:
3855-    base::message_loop::message_pump_win::tests::delayed_run_time_bounds_the_wait
3856-
3857:test result: FAILED. 3417 passed; 1 failed; 26 ignored; 0 measured; 0 filtered out; finished in 2.36s
3858-
3859:error: test failed, to rerun pass `-p apiclient-net-stack --lib`
3860-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-8c29a7153ad04f69.exe)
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
3873-test identity::tests::lines ... ok
3874-test surface::tests::an_attacker_root_colours_every_provenance ... ok
3875-test identity::tests::kinds_are_the_header ... ok
3876-test surface::tests::changes_since_a_revision ... ok
3877-
3878-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
3879-
3880-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-58af504608011358.exe)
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
exit: 0
seconds: 19
```
   Compiling typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 10.80s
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
alternate desktop	("sbox_alternate_desktop_0x27BC|sbox_alternate_desktop_0x27BC", Code(0))	"Default"	holds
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
seconds: 124
```
   Compiling synstructure v0.14.0
   Compiling hmac v0.13.0
   Compiling inout v0.2.6
   Compiling base16ct v1.0.0
   Compiling version_check v0.9.5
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
   Compiling writeable v0.6.4
   Compiling litemap v0.8.3
   Compiling zerovec v0.11.9
   Compiling zerotrie v0.2.5
   Compiling elliptic-curve v0.14.3
   Compiling primefield v0.14.0
   Compiling tinystr v0.8.5
   Compiling potential_utf v0.1.6
   Compiling utf8_iter v1.1.0
   Compiling icu_locale_core v2.4.0
   Compiling cipher v0.5.2
   Compiling universal-hash v0.6.1
   Compiling icu_normalizer_data v2.3.0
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
   Compiling icu_properties v2.3.0
   Compiling icu_normalizer v2.3.0
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling getrandom v0.4.3
   Compiling libc v0.2.191
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling windows-link v0.2.1
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
   Compiling windows-sys v0.61.2
   Compiling ghash v0.6.0
   Compiling digest v0.10.7
   Compiling idna_adapter v1.2.2
   Compiling ctr v0.10.1
   Compiling chacha20 v0.10.2
   Compiling aes v0.9.4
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
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1m 47s
[native-host] cargo build --locked --profile host-dev -p apiclient-net --example net_send_replay (target D:\a\APIClient\APIClient\engine\.work\cargo-host-f3c960598a5e9037c4cf8e4aa06c0181, locked with its copies)
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.34s
sandbox control	exec Terminated(-1073741790)	idle Code(0)
@PROCESS {"role":"network","zone_pid":3624,"pids":[5732]}
reply	200	h2	2
reply	200	h2	2
connections: A 2 (1 without a request) B 1 (0 without a request); requests: A 2 B 2
0 differences: 0 caused by a managed Chrome policy, 0 not
```

red steps: 1
