# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: 20f9b5c0b249e7fcfddb28177fdaa6374a78b5a5
run: https://github.com/NDevTK/APIClient/actions/runs/52252109635 attempt 2

## toolchain
command: rustc -vV
exit: 0
seconds: 0
```
rustc 1.101.0 (4fe83d837 2026-12-22)
binary: rustc
commit-hash: 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25
commit-date: 2026-12-22
host: aarch64-apple-darwin
release: 1.101.0
LLVM version: 23.1.8
```

## clippy (probe)
command: cargo clippy --locked -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 5
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
    Checking apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
    Checking apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 5.19s
```

## windows
command: env cargo test --locked -p apiclient-window --test system
exit: 0
seconds: 23
```
  Downloaded objc2-encode v4.1.0
  Downloaded block2 v0.5.1
  Downloaded objc2-core-image v0.2.2
  Downloaded objc2-quartz-core v0.2.2
  Downloaded quote v1.0.47
  Downloaded core-graphics v0.23.2
  Downloaded objc-sys v0.3.5
  Downloaded objc2-core-data v0.2.2
  Downloaded objc2-quartz-core v0.3.2
  Downloaded pin-project-lite v0.2.18
  Downloaded unicode-ident v1.0.27
  Downloaded bitflags v1.3.2
  Downloaded core-foundation-sys v0.8.7
  Downloaded raw-window-handle v0.6.2
  Downloaded tracing-core v0.1.36
  Downloaded bitflags v2.13.2
  Downloaded proc-macro2 v1.0.107
  Downloaded serde_core v1.0.229
  Downloaded softbuffer v0.4.8
  Downloaded dispatch2 v0.3.1
  Downloaded serde v1.0.229
  Downloaded objc2-metal v0.2.2
  Downloaded objc2-core-foundation v0.3.2
  Downloaded objc2-core-graphics v0.3.2
  Downloaded objc2 v0.5.3
  Downloaded objc2-foundation v0.2.2
  Downloaded objc2 v0.6.5
  Downloaded syn v3.0.10
  Downloaded objc2-app-kit v0.2.2
  Downloaded objc2-foundation v0.3.2
  Downloaded tracing v0.1.44
  Downloaded winit v0.30.12
   Compiling objc2-encode v4.1.0
   Compiling proc-macro2 v1.0.107
   Compiling bitflags v2.13.2
   Compiling unicode-ident v1.0.27
   Compiling objc-sys v0.3.5
   Compiling objc2 v0.6.5
   Compiling quote v1.0.47
   Compiling objc2 v0.5.3
   Compiling syn v3.0.10
   Compiling objc2-core-foundation v0.3.2
   Compiling libc v0.2.191
   Compiling core-foundation-sys v0.8.7
   Compiling block2 v0.5.1
   Compiling core-foundation v0.9.4
   Compiling cfg_aliases v0.2.2
   Compiling dispatch v0.2.0
   Compiling tracing-core v0.1.36
   Compiling pin-project-lite v0.2.18
   Compiling foreign-types-shared v0.3.1
   Compiling bitflags v1.3.2
   Compiling core-graphics-types v0.1.3
   Compiling tracing v0.1.44
   Compiling objc2-foundation v0.2.2
   Compiling winit v0.30.12
   Compiling foreign-types-macros v0.2.4
   Compiling objc2-foundation v0.3.2
   Compiling foreign-types v0.5.0
   Compiling raw-window-handle v0.6.2
   Compiling core-graphics v0.23.2
   Compiling objc2-quartz-core v0.3.2
   Compiling objc2-core-graphics v0.3.2
   Compiling smol_str v0.2.2
   Compiling dpi v0.1.2
   Compiling cursor-icon v1.2.0
   Compiling softbuffer v0.4.8
   Compiling objc2-app-kit v0.2.2
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
    Finished `test` profile [optimized] target(s) in 18.21s
     Running tests/system.rs (target/debug/build/apiclient-window/743e7a85aa46a1a7/out/system-743e7a85aa46a1a7)
A is drawn
B is open
B is drawn
a key in B
a key in A
B is drawn after A closed
a key in B
B stands where it is told to
two windows in the system's loop: ok
```
ran:
```
     Running tests/system.rs (target/debug/build/apiclient-window/743e7a85aa46a1a7/out/system-743e7a85aa46a1a7)
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 11
```
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 2.55s
     Running `target/debug/examples/sandbox_probe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=1", Some(Ended(Code(0))), "ok")	"ok"	holds
renderer role sealed: exec	Code(126)	Code(0)	holds
network role sealed: exec	Code(126)	Code(0)	holds
Seatbelt: the renderer role reads no file	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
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
     Running `target/debug/examples/sandbox_probe`
```

## font process
command: cargo test --locked -p apiclient-fonts --no-fail-fast
exit: 0
seconds: 34
```
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[2857]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2857],"exit":"code","status":0}
ok    too-long: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-too-long-2843/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2856],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[2858]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2858],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[2859]}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[2860]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2860],"exit":"code","status":0}
ok    another-form: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-form-2843/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2859],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[2861]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2861],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[2862]}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[2863]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2863],"exit":"code","status":0}
ok    a-part: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-a-part-2843/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2862],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[2864]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2864],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[2865]}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[2866]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2866],"exit":"code","status":0}
ok    another-file: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-file-2843/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2865],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[2867]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[2867],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3081]}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3082]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3082],"exit":"code","status":0}
ok    without-end: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-without-end-2843/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3081],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3083]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3083],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3084]}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3085]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3085],"exit":"code","status":0}
ok    ends: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-ends-2843/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3084],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3086]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3086],"exit":"code","status":101}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3087]}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3088]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3088],"exit":"code","status":0}
ok    killed: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-killed-2843/fonts/b.ttf: the font process ended (Code(101))
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3087],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3089]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3089],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3303]}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3304]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3304],"exit":"code","status":0}
ok    silent: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-silent-2843/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3303],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2843,"pids":[3305]}
@ENDED {"role":"fonts","zone_pid":2843,"pids":[3305],"exit":"code","status":0}
ok    the machine: Made { files: 374, read: 374, skipped: 4, fonts: 2610, unread: [], refused: [] }
      Generic { kind: Standard, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(384320) bytes
      Generic { kind: Serif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(384320) bytes
      Generic { kind: SansSerif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(1), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(421692) bytes
      Generic { kind: Monospace, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(2), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(630420) bytes
      Generic { kind: SystemUi, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(7909644) bytes
      Character { character: 1046, language: Str("ru") }: Some(Font { file: File(1), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(421692) bytes
      Character { character: 1576, language: Str("ar") }: Some(Font { file: File(4), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(304356) bytes
      Character { character: 1488, language: Str("he") }: Some(Font { file: File(5), instance: 0, look: Look { weight: 500, width: 5, slant: Upright } }), Some(1142716) bytes
      Character { character: 3585, language: Str("th") }: Some(Font { file: File(6), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(987180) bytes
      Character { character: 2325, language: Str("hi") }: Some(Font { file: File(7), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(279308) bytes
      Character { character: 19968, language: Str("ja") }: Some(Font { file: File(8), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(7232648) bytes
      Character { character: 19968, language: Str("zh-CN") }: Some(Font { file: File(9), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(55327800) bytes
      Character { character: 19968, language: Str("zh-TW") }: Some(Font { file: File(10), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(55353376) bytes
      Character { character: 44032, language: Str("ko") }: Some(Font { file: File(11), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(3180896) bytes
      Character { character: 8704, language: Str("en") }: Some(Font { file: File(12), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(897936) bytes
      Character { character: 128512, language: Str("en") }: Some(Font { file: File(13), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(191891376) bytes
      Character { character: 128512, language: Str("und-Zsye") }: Some(Font { file: File(13), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(191891376) bytes
font_process: every row holds
   Doc-tests apiclient_fonts

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/build/apiclient-fonts/c870fcd36048af31/out/apiclient_fonts-c870fcd36048af31)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
     Running ../../testing/native/font_process.rs (target/debug/build/apiclient-fonts/8adf2890120c893b/out/font_process-8adf2890120c893b)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 0
seconds: 10
```
test curve25519::curve25519::tests::test_vector ... ok
test curve25519::curve25519::tests::iterated ... ok
test curve25519::ed25519::tests::a_key_off_the_curve_is_refused ... ok
test curve25519::ed25519::tests::a_scalar_past_the_order_is_refused ... ok
test curve25519::ed25519::tests::rfc_8032 ... ok
test curve25519::ed25519::tests::scalars ... ok
test digest::tests::a_hash_goes_on_from_its_state ... ok
test digest::tests::sizes_and_abc ... ok
test digest::tests::the_portable_compressions_give_the_standard_s_digests ... ok
test curve25519::ed25519::tests::a_changed_signature_key_or_message_is_refused ... ok
test ec::ec_test::malformed_points_are_refused ... ok
test bn::bn_test::mod_exp_test_vectors ... ok
test ec::ec_test::ecdh ... ok
test ecdsa::ecdsa_test::verify_vectors ... ok
test file_test::tests::instructions_and_repeated_keys ... ok
test hkdf::tests::output_too_large ... ok
test hkdf::tests::test_vectors ... ok
test hmac::tests::rfc4231_vectors ... ok
test hmac::tests::test_vectors ... ok
test hmac::tests::update_after_final - should panic ... ok
test internal::tests::constant_time_primitives ... ok
test keccak::tests::keccak_test_vectors ... ok
test keccak::tests::multi_pass ... ok
test keccak::tests::sha3_squeezes_once - should panic ... ok
test mem::tests::crypto_memcmp_compares_every_byte ... ok
test mldsa::tests::hint_bit_unpack_refuses_malformed_hints ... ok
test mldsa::tests::ntt_roots_table ... ok
test mldsa::tests::ntt_round_trip ... ok
test mldsa::tests::public_key_from_seed_matches_keygen_vectors ... ok
test mlkem::tests::basic768 ... ok
test mlkem::tests::compress_and_decompress_round ... ok
test mlkem::tests::implicit_rejection ... ok
test poly1305::poly1305_test::implementations_agree ... ok
test poly1305::poly1305_test::test_vectors ... ok
test rsa::rsa_test::a_generation_without_primes_ends ... ok
test rsa::rsa_test::an_operation_goes_on_from_its_words ... ok
test rsa::rsa_test::asn1_negative_modulus ... ok
test rsa::rsa_test::bad_exponent ... ok
test rsa::rsa_test::encrypt_round_trip ... ok
test rsa::rsa_test::key_limits ... ok
test rsa::rsa_test::keys_are_generated ... ok
test rsa::rsa_test::keys_that_do_not_hold_are_refused ... ok
test rsa::rsa_test::oaep_known_answers_and_round_trips ... ok
test rsa::rsa_test::test_decrypt ... ok
test rsa::rsa_test::verify ... ok
test sha::tests::digest_test_vectors ... ok
test sha::tests::hardware_paths_agree_with_nohw ... ok
test sha::tests::sha1_transform_is_one_compression ... ok
test sha::tests::split_updates_agree ... ok
test vectors::boringssl_ed25519 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::boringssl_keccak_tests ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::boringssl_mlkem768 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::boringssl_mlkem768_iterate ... ignored, BoringSSL runs it only in optimized builds; testing/net_stack_vectors.sh runs it in release
test vectors::cavp_sha ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_aes_cbc ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_aes_gcm ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_chacha20_poly1305 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_ecdh ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_ecdsa ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_ed25519 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_hkdf ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_hmac ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_mlkem768 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_mlkem768_encaps ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_mlkem768_keygen_seed ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_mlkem768_semi_expanded_decaps ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_rsa_oaep ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_rsa_pkcs1_sign ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_x25519 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test ecdsa::ecdsa_test::sign_vectors ... ok
test ec::ec_test::scalar_base_mult ... ok

test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.05s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/build/crypto/0f68997b5ce90f7d/out/crypto-0f68997b5ce90f7d)
test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.05s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 1
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 0.62s
     Running `target/debug/examples/hostile_engine`
/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/hostile-engine-3533/victim: replacing existing signature
a file read	refused 1	done	holds
a file written	refused 1	done	holds
a file removed	refused 1	done	holds
a device opened	refused 1	done	holds
a TCP connection	refused 1	done	holds
a datagram	refused 1	done	holds
a TCP listener	refused 1	done	holds
a local socket	refused 1	done	holds
another process killed	refused 1	done	holds
another process's memory read	refused 5	done	holds
what another process is, read	refused 1	done	holds
the machine's processes listed	refused 1	done	holds
another program run	refused 1	done	holds
a second process	refused 1	done	holds
the window server's port	refused 1100	done	holds
the pasteboard's port	refused 1100	done	holds
a driver's user client	refused 0xe00002e2	done	holds
memory shared by name	refused 1	done	holds
a setting of the system read	refused 1	done	holds
written memory made to run	done	done	open
  open: no profile forbids it; a signed program without the right to make code is what refuses it
memory that is written and run at once	refused 22	done	holds
more memory than its limit	done	done	open
  open: nothing limits what a program commits on macOS
every operation Seatbelt knows, of no object in particular	allowed ["syscall-mach", "syscall-mig"], unknown ["ipc-posix-issue-extension", "ipc-posix-shm-read-metadata", "load-unsigned-code", "mach-kernel-endpoint", "mach-message-send", "mach-per-user-lookup", "process-codesigning-blob-get", "process-codesigning-cdhash-get", "process-codesigning-entitlements-blob-get", "process-codesigning-identity-get", "process-codesigning-status-get", "process-codesigning-status-set", "process-codesigning-teamid-get", "process-codesigning-text-offset-get", "user-preference-managed"]	146 asked	holds
```
ran:
```
     Running `target/debug/examples/hostile_engine`
```

## renderer process
command: bash -c cargo build --locked -p apiclient-host -p apiclient-net-process \
  && cargo test --locked -p apiclient-renderer-process
exit: 101
seconds: 3010
```
    [host] @RECORD {"address":"http://localhost:49422/text","endpoints":["GET http://localhost:49422/text"],"identity":"endpoint 82d4025d8a1c536e20fa89525ac59fc2","kind":"Call","method":"GET","provenance":"Observed","resolved":"http://localhost:49422/text","url":"http://localhost:49422/"}
    [host] @FRAME {"shown":true,"url":"http://far.test:49422/frame"}
    [host] @GAP {"on":"Visit","url":"http://localhost:49422/","what":"what a replaced element shows"}
    [host] @RECORD {"address":"http://localhost:49422/image","endpoints":["GET http://localhost:49422/image"],"identity":"endpoint d29369aba6f1088ae5e41bf8746989a0","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:49422/image?style","url":"http://localhost:49422/"}
    [host] @FRAMELOADED {"url":"data:text/html,<p>a"}
    [host] @SOLVERGONE {"url":"http://localhost:49422/","why":"it broke the conversation: Request(Request(23))"}
    [host] @PAGEGONE {"url":"http://localhost:49422/","why":"it broke the conversation: Request(Request(23))"}
    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
FAIL --seed 20 --changes 23.6.15582474,102.6.14788335: Changes([(23, Byte, 15582474), (102, Byte, 14788335)]): it does not end
    [host] @RECORD {"address":"ws://localhost:49709/socket","endpoints":["GET ws://localhost:49709/socket"],"identity":"endpoint 2031145d937a0f8d59171338795cafec","kind":"Call","method":"GET","provenance":"Observed","resolved":"ws://localhost:49709/socket","url":"http://localhost:49709/"}
    [host] @RECORD {"address":"http://localhost:49709/worker.js","endpoints":["GET http://localhost:49709/worker.js"],"identity":"endpoint 29cf50b18511197a0a50abb7bc264c67","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:49709/worker.js","url":"http://localhost:49709/"}
    [host] @GAP {"on":"Page","url":"http://localhost:49709/","what":"a message of another page had no turn yet, and the page hears it"}
    [host] @RECORD {"address":"http://localhost:49709/audio","endpoints":["GET http://localhost:49709/audio"],"identity":"endpoint 2d9e0fad82e9a6c3a572c4a664e1dd21","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:49709/audio","url":"http://localhost:49709/"}
    [host] @RECORD {"address":"http://localhost:49709/events","endpoints":["GET http://localhost:49709/events"],"identity":"endpoint 63e220736d2d9011d0b01a792979ab9f","kind":"Call","method":"GET","provenance":"Observed","resolved":"http://localhost:49709/events","url":"http://localhost:49709/"}
    [host] @RECORD {"address":"http://localhost:49709/dependency.js","endpoints":["GET http://localhost:49709/dependency.js"],"identity":"endpoint 79c499ef1dc62e9e50634d7c1b32768a","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:49709/dependency.js","url":"http://localhost:49709/"}
    [host] @SOLVERGONE {"url":"http://localhost:49709/","why":"it broke the conversation: Request(Request(45))"}
    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
FAIL --seed 25 --changes 9.3.7743882: Changes([(9, Behind, 7743882)]): it does not end
    [host] @RECORD {"address":"http://localhost:49995/image","endpoints":["GET http://localhost:49995/image"],"identity":"endpoint 7ac0025b877205a3a46fb14151d295e6","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:49995/image","url":"http://localhost:49995/"}
    [host] @RECORD {"address":"http://far.test:49995/image","endpoints":["GET http://far.test:49995/image"],"identity":"endpoint 4fed1acc68bbe1d597a6c55a8efb71cd","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://far.test:49995/image","url":"http://localhost:49995/"}
    [host] @RECORD {"address":"http://localhost:49995/module.js","endpoints":["GET http://localhost:49995/module.js"],"identity":"endpoint d8c7cc5bab2949f933643eaeb6ce3462","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:49995/module.js","url":"http://localhost:49995/"}
    [host] @RECORD {"address":"http://localhost:49995/frame","endpoints":["GET http://localhost:49995/frame"],"identity":"endpoint 10087465710bbfb38a93b0de26e0f33b","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:49995/frame","url":"http://localhost:49995/"}
    [host] @RECORD {"address":"http://far.test:49995/frame","endpoints":["GET http://far.test:49995/frame"],"identity":"endpoint 2aa5b9b90d6d21f593af74e4fe09735a","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://far.test:49995/frame","url":"http://localhost:49995/"}
    [host] @SOLVERGONE {"url":"http://localhost:49995/","why":"it broke the conversation: Order(Document(1))"}
    [host] @PAGEGONE {"url":"http://localhost:49995/","why":"it broke the conversation: Order(Document(1))"}
    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
FAIL --seed 35 --changes 49.7.9617: Changes([(49, Says, 9617)]): it does not end
    [host] @FRAME {"shown":true,"url":"data:text/html,<p>a"}
    [host] @RECORD {"address":"http://localhost:50072/text","endpoints":["GET http://localhost:50072/text"],"identity":"endpoint 17d986dc5b0a4d8efd69da010e248cae","kind":"Call","method":"GET","provenance":"Observed","resolved":"http://localhost:50072/text","url":"http://localhost:50072/"}
    [host] @RECORD {"address":"http://localhost:50072/more.css","endpoints":["GET http://localhost:50072/more.css"],"identity":"endpoint 6afc63580b5eef742bd04e4b1d61734c","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:50072/more.css","url":"http://localhost:50072/"}
    [host] @FRAME {"shown":true,"url":"http://far.test:50072/frame"}
    [host] @FRAMELOADED {"url":"data:text/html,<p>a"}
    [host] @SOLVERGONE {"url":"http://localhost:50072/","why":"it broke the conversation: Request(Request(22))"}
    [host] @PAGEGONE {"url":"http://localhost:50072/","why":"it broke the conversation: Request(Request(16))"}
    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
FAIL --seed 40 --changes 31.3.13930115: Changes([(31, Behind, 13930115)]): it does not end
    [host] @SOLVERGONE {"url":"http://localhost:50204/","why":"it broke the conversation: Order(Document(1))"}
    [host] @RECORD {"address":"http://localhost:50204/font","endpoints":["GET http://localhost:50204/font"],"identity":"endpoint 582001aa5c3e6c9abf276f47d7aa951a","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:50204/font","url":"http://localhost:50204/"}
    [host] @FRAME {"shown":true,"url":"http://far.test:50204/frame"}
    [host] @FRAME {"shown":true,"url":"about:srcdoc"}
    [host] @FRAME {"shown":true,"url":"data:text/html,<p>a"}
    [host] @GAP {"on":"Page","url":"http://localhost:50204/","what":"a message of another page had no turn yet, and the page hears it"}
    [host] @PAGEGONE {"url":"http://localhost:50204/?pushed","why":"it broke the conversation: Order(Document(1))"}
    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
FAIL --seed 45 --changes 4.7.13354650: Changes([(4, Says, 13354650)]): it does not end
    @PROCESS {"role":"network","zone_pid":55508,"pids":[55509]}
    [host] @SEED {"computedType":"text/html","seed":"http://localhost:50377/","status":200,"url":"http://localhost:50377/"}
    [host] @SOLVING {"solved":true,"url":"http://localhost:50377/"}
    [host] @FONTS {"files":374,"fonts":2610,"read":0,"refused":[],"skipped":4}
    [host] @PAGEGONE {"url":"http://localhost:50377/","why":"it broke the conversation: Request(Request(7))"}
FAIL --seed 50 --changes 50.0.1032867: Changes([(50, Drops, 1032867)]): it does not end
    [host] @FRAME {"shown":true,"url":"about:srcdoc"}
    [host] @FRAME {"shown":true,"url":"data:text/html,<p>a"}
    [host] @RECORD {"address":"http://localhost:50487/more.css","endpoints":["GET http://localhost:50487/more.css"],"identity":"endpoint cb3f8a84b918f7dbeba26e8610d938d7","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:50487/more.css","url":"http://localhost:50487/"}
    [host] @FRAME {"shown":true,"url":"http://far.test:50487/frame"}
    [host] @SOLVERGONE {"url":"http://localhost:50487/","why":"it broke the conversation: Request(Request(29))"}
    [host] @PAGEGONE {"url":"http://localhost:50487/","why":"it broke the conversation: Request(Request(23))"}
    [host] @GAP {"on":"Page","url":"http://localhost:50487/","what":"a message of another page had no turn yet, and the page hears it"}
    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
FAIL --seed 60 --changes 2.2.12637847: Changes([(2, Later, 12637847)]): it does not end
    @PROCESS {"role":"network","zone_pid":65786,"pids":[65787]}
    [host] @SEED {"computedType":"text/html","seed":"http://localhost:50511/","status":200,"url":"http://localhost:50511/"}
    [host] @SOLVING {"solved":true,"url":"http://localhost:50511/"}
    [host] @FONTS {"files":374,"fonts":2610,"read":0,"refused":[],"skipped":4}
    [host] @PAGEGONE {"url":"http://localhost:50511/","why":"it broke the conversation: Request(Request(5))"}
FAIL --seed 55 --changes 176.6.4851567,28.6.5040785: Changes([(176, Byte, 4851567), (28, Byte, 5040785)]): it does not end
    @ENDED {"role":"fonts","zone_pid":82046,"pids":[82052],"exit":"code","status":0}
    [host] @FONTS {"files":374,"fonts":2610,"read":374,"refused":[],"skipped":4}
    [host] @FRAME {"shown":true,"url":"about:srcdoc"}
    [host] @FRAME {"shown":true,"url":"data:text/html,<p>a"}
    [host] @RECORD {"address":"http://localhost:50584/font","endpoints":["GET http://localhost:50584/font"],"identity":"endpoint 7386d5e896eb7c8d7b6675a7ad4f484d","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:50584/font","url":"http://localhost:50584/"}
    [host] @SOLVERGONE {"url":"http://localhost:50584/","why":"it broke the conversation: the address \"\\u{7}ttp://localhost:50584/more.css\""}
    [host] @PAGEGONE {"url":"http://localhost:50584/","why":"it broke the conversation: Request(Request(14))"}
    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
60 runs from the seed 1 on, 10 failed

thread 'main' (28647) panicked at renderer_process/../testing/native/changed_words.rs:741:5:
each failure above says what is not well
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
error: test failed, to rerun pass `-p apiclient-renderer-process --test changed_words`
```
ran:
```
     Running unittests src/lib.rs (target/debug/build/apiclient-renderer-process/08b69bee4308ae50/out/apiclient_renderer_process-08b69bee4308ae50)
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
     Running unittests src/main.rs (target/debug/build/apiclient-renderer-process/790d347c9ba57ae3/out/apiclient_renderer_process-790d347c9ba57ae3)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/changed_words.rs (target/debug/build/apiclient-renderer-process/77efef94a04e4c96/out/changed_words-77efef94a04e4c96)
```
reasons:
```
165-    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
166-60 runs from the seed 1 on, 10 failed
167-
168:thread 'main' (28647) panicked at renderer_process/../testing/native/changed_words.rs:741:5:
169-each failure above says what is not well
170-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
171:error: test failed, to rerun pass `-p apiclient-renderer-process --test changed_words`
```

## page alone
command: bash -c node tools/host_build.mjs dev && node testing/page_alone_native.mjs --host out/apiclient-host
exit: 1
seconds: 57
```
[host-build] cargo build -p apiclient-host -p apiclient-net-process -p apiclient-renderer-process
   Compiling apiclient-renderer-process v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer_process)
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
    Finished `dev` profile [optimized] target(s) in 27.39s
/Users/runner/work/APIClient/APIClient/out/apiclient-host
/Users/runner/work/APIClient/APIClient/out/apiclient-net-process
/Users/runner/work/APIClient/APIClient/out/apiclient-renderer-process
  PASS the page is shown and scrolled while the solver works (0 killed, gone: none, colour 00c800, status 0)
  PASS the solver finds what a reply of the visit leads to, and the server is asked once (1 asked)
  FAIL with the solver killed, the page is still there (1 killed, gone: none, colour 00c800, status 0)
  PASS with the page killed, the window says so and the solver goes on (1 killed, gone: PAGEGONE, colour ffffff, status 0)
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 2
