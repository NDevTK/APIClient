# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: e43f7343b6f1cb4f3bf4539c63ac4f578cb7d433
run: https://github.com/NDevTK/APIClient/actions/runs/52292235840 attempt 1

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
    Finished `dev` profile [optimized] target(s) in 5.41s
```

## windows
command: env cargo test --locked -p apiclient-window --test system
exit: 0
seconds: 17
```
  Downloaded tracing v0.1.44
  Downloaded objc2-core-data v0.2.2
  Downloaded serde v1.0.229
  Downloaded bitflags v2.13.2
  Downloaded block2 v0.5.1
  Downloaded core-graphics v0.23.2
  Downloaded objc2 v0.6.5
  Downloaded objc2-foundation v0.3.2
  Downloaded pin-project-lite v0.2.18
  Downloaded quote v1.0.47
  Downloaded core-graphics-types v0.1.3
  Downloaded cursor-icon v1.2.0
  Downloaded dpi v0.1.2
  Downloaded foreign-types v0.5.0
  Downloaded foreign-types-shared v0.3.1
  Downloaded objc-sys v0.3.5
  Downloaded objc2-quartz-core v0.2.2
  Downloaded objc2-quartz-core v0.3.2
  Downloaded proc-macro2 v1.0.107
  Downloaded raw-window-handle v0.6.2
  Downloaded unicode-ident v1.0.27
  Downloaded softbuffer v0.4.8
  Downloaded tracing-core v0.1.36
  Downloaded objc2-encode v4.1.0
  Downloaded objc2-core-graphics v0.3.2
  Downloaded serde_core v1.0.229
  Downloaded objc2-core-foundation v0.3.2
  Downloaded objc2 v0.5.3
  Downloaded objc2-foundation v0.2.2
  Downloaded objc2-app-kit v0.2.2
  Downloaded syn v3.0.10
  Downloaded winit v0.30.12
   Compiling objc2-encode v4.1.0
   Compiling proc-macro2 v1.0.107
   Compiling bitflags v2.13.2
   Compiling quote v1.0.47
   Compiling objc-sys v0.3.5
   Compiling unicode-ident v1.0.27
   Compiling objc2 v0.6.5
   Compiling objc2 v0.5.3
   Compiling syn v3.0.10
   Compiling objc2-core-foundation v0.3.2
   Compiling libc v0.2.191
   Compiling core-foundation-sys v0.8.7
   Compiling core-foundation v0.9.4
   Compiling block2 v0.5.1
   Compiling tracing-core v0.1.36
   Compiling cfg_aliases v0.2.2
   Compiling pin-project-lite v0.2.18
   Compiling bitflags v1.3.2
   Compiling foreign-types-shared v0.3.1
   Compiling dispatch v0.2.0
   Compiling objc2-foundation v0.2.2
   Compiling core-graphics-types v0.1.3
   Compiling tracing v0.1.44
   Compiling foreign-types-macros v0.2.4
   Compiling winit v0.30.12
   Compiling foreign-types v0.5.0
   Compiling objc2-foundation v0.3.2
   Compiling raw-window-handle v0.6.2
   Compiling core-graphics v0.23.2
   Compiling objc2-core-graphics v0.3.2
   Compiling objc2-quartz-core v0.3.2
   Compiling dpi v0.1.2
   Compiling smol_str v0.2.2
   Compiling cursor-icon v1.2.0
   Compiling softbuffer v0.4.8
   Compiling objc2-app-kit v0.2.2
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
    Finished `test` profile [optimized] target(s) in 12.71s
     Running tests/system.rs (target/debug/build/apiclient-window/133c214e7d599406/out/system-133c214e7d599406)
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
     Running tests/system.rs (target/debug/build/apiclient-window/133c214e7d599406/out/system-133c214e7d599406)
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 12
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
    Finished `dev` profile [optimized] target(s) in 2.80s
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
seconds: 37
```
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2741]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2741],"exit":"code","status":0}
ok    too-long: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-too-long-2726/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2740],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2742]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2742],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2743]}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2744]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2744],"exit":"code","status":0}
ok    another-form: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-form-2726/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2743],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2745]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2746]}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2747]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2747],"exit":"code","status":0}
ok    a-part: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-a-part-2726/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2746],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2748]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2748],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2749]}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2750]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2750],"exit":"code","status":0}
ok    another-file: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-file-2726/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2749],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2751]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2751],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2967]}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2968]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2968],"exit":"code","status":0}
ok    without-end: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-without-end-2726/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2967],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2969]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2970]}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2971]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2971],"exit":"code","status":0}
ok    ends: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-ends-2726/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2970],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2972]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2972],"exit":"code","status":101}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2973]}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2974]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2974],"exit":"code","status":0}
ok    killed: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-killed-2726/fonts/b.ttf: the font process ended (Code(101))
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2973],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[2975]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[2975],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[3206]}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[3207]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[3207],"exit":"code","status":0}
ok    silent: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-silent-2726/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":2726,"pids":[3206],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2726,"pids":[3208]}
@ENDED {"role":"fonts","zone_pid":2726,"pids":[3208],"exit":"code","status":0}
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
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
     Running ../../testing/native/font_process.rs (target/debug/build/apiclient-fonts/8adf2890120c893b/out/font_process-8adf2890120c893b)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 0
seconds: 16
```
test curve25519::curve25519::tests::test_vector ... ok
test curve25519::curve25519::tests::iterated ... ok
test curve25519::ed25519::tests::a_key_off_the_curve_is_refused ... ok
test curve25519::ed25519::tests::a_scalar_past_the_order_is_refused ... ok
test curve25519::ed25519::tests::rfc_8032 ... ok
test curve25519::ed25519::tests::scalars ... ok
test digest::tests::a_hash_goes_on_from_its_state ... ok
test digest::tests::sizes_and_abc ... ok
test bn::bn_test::mod_exp_test_vectors ... ok
test digest::tests::the_portable_compressions_give_the_standard_s_digests ... ok
test ec::ec_test::malformed_points_are_refused ... ok
test curve25519::ed25519::tests::a_changed_signature_key_or_message_is_refused ... ok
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

test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.69s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/build/crypto/0f68997b5ce90f7d/out/crypto-0f68997b5ce90f7d)
test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.69s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 2
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 1.26s
     Running `target/debug/examples/hostile_engine`
/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/hostile-engine-3476/victim: replacing existing signature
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
seconds: 858
```
   Compiling renderer-canvas v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/canvas)
   Compiling renderer-faces v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/faces)
   Compiling renderer-xml v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/xml)
   Compiling renderer-paint v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/paint)
   Compiling renderer-web v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/web)
   Compiling zmij v1.0.23
   Compiling serde_core v1.0.229
   Compiling apiclient-images v0.0.0 (/Users/runner/work/APIClient/APIClient/host/images)
   Compiling serde_json v1.0.154
   Compiling media v0.0.0 (/Users/runner/work/APIClient/APIClient/media)
   Compiling memchr v2.8.3
   Compiling itoa v1.0.19
   Compiling renderer-page v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/page)
   Compiling renderer-solver v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/solver)
   Compiling apiclient-renderer-process v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer_process)
    Finished `test` profile [optimized] target(s) in 3m 01s
     Running unittests src/lib.rs (target/debug/build/apiclient-renderer-process/03bc5878eac41549/out/apiclient_renderer_process-03bc5878eac41549)

running 9 tests
test hands::tests::each_piece_is_done_once ... ok
test layers::tests::a_frame_of_another_renderer_is_a_layer_of_its_own ... ok
test layers::tests::what_is_too_much_for_the_window_is_drawn_into_one_picture ... ok
test layers::tests::what_stands_still_is_a_layer_of_its_own ... ok
test sockets::tests::a_long_message_waits_for_room ... ok
test layers::tests::what_scrolls_and_what_turns_have_layers_of_their_own ... ok
test images::tests::a_picture_is_turned_as_its_file_says ... ok
test vectors::tests::a_drawing_stands_in_the_place_of_its_image ... ok
test vectors::tests::a_fragment_names_what_is_seen ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

     Running unittests src/main.rs (target/debug/build/apiclient-renderer-process/06145c60a8f32350/out/apiclient_renderer_process-06145c60a8f32350)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/changed_words.rs (target/debug/build/apiclient-renderer-process/fbaf5fbb3cd5590b/out/changed_words-fbaf5fbb3cd5590b)
FAIL --seed 15 --changes 71.0.13218135,15.2.9992941,40.6.6585886,117.5.10769974,156.1.5995126: Changes([(71, Drops, 13218135), (15, Later, 9992941), (40, Byte, 6585886), (117, Document, 10769974), (156, Twice, 5995126)]): it does not end
    [host] @FRAMELOADED {"url":"http://far.test:49318/frame?b"}
    [host] @FRAME {"shown":true,"url":"http://localhost:49318/frame"}
    [host] @FRAMELOADED {"url":"data:text/html,<p>a"}
    [host] @THREW {"on":"Visit","url":"http://localhost:49318/frame","what":"SecurityError: Failed to set the 'cookie' property on 'Document': The document is sandboxed and lacks the 'allow-same-origin' flag."}
    [host] @FRAMELOADED {"url":"http://localhost:49318/frame"}
    [host] @FRAMELOADED {"url":"about:srcdoc"}
    [host] @GAP {"on":"Page","url":"http://localhost:49318/","what":"a message of another page had no turn yet, and the page hears it"}
    [host] @PAGEGONE {"url":"http://localhost:49318/","why":"it broke the conversation: Request(Request(35))"}
FAIL --seed 25 --changes 9.3.7743882,146.5.10976571,395.3.12869255: Changes([(9, Behind, 7743882), (146, Document, 10976571), (395, Behind, 12869255)]): it does not end
    [host] @RECORD {"address":"http://localhost:49653/module.js","endpoints":["GET http://localhost:49653/module.js"],"identity":"endpoint 88032bed22e367afda27d3071a8ee4d4","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:49653/module.js","url":"http://localhost:49653/"}
    [host] @RECORD {"address":"http://localhost:49653/frame","endpoints":["GET http://localhost:49653/frame"],"identity":"endpoint ed727606c8520cdc4dd8367803413ae1","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://localhost:49653/frame","url":"http://localhost:49653/"}
    [host] @RECORD {"address":"http://far.test:49653/frame","endpoints":["GET http://far.test:49653/frame"],"identity":"endpoint 8d4b9f1fafd5e7517711481f9df17bb2","kind":"Asset","method":"GET","provenance":"Observed","resolved":"http://far.test:49653/frame","url":"http://localhost:49653/"}
    [host] @SOLVERGONE {"url":"http://localhost:49653/","why":"it broke the conversation: Order(Document(1))"}
    [host] @PAGEGONE {"url":"http://localhost:49653/","why":"it broke the conversation: Order(Document(1))"}
    @ENDED {"role":"fonts","zone_pid":13292,"pids":[13295],"exit":"code","status":0}
    [host] @FONTS {"files":374,"fonts":2610,"read":374,"refused":[],"skipped":4}
    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
FAIL --seed 35 --changes 149.4.7934497,474.5.15029142,60.3.15294277,49.7.9617: Changes([(149, Number, 7934497), (474, Document, 15029142), (60, Behind, 15294277), (49, Says, 9617)]): it does not end
    [host] @FRAMELOADED {"url":"http://far.test:50027/frame?b"}
    [host] @FRAME {"shown":true,"url":"http://localhost:50027/frame"}
    [host] @THREW {"on":"Visit","url":"http://localhost:50027/frame","what":"SecurityError: Failed to set the 'cookie' property on 'Document': The document is sandboxed and lacks the 'allow-same-origin' flag."}
    [host] @FRAMELOADED {"url":"http://localhost:50027/frame"}
    [host] @FRAMELOADED {"url":"about:srcdoc"}
    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
    [host] @GAP {"on":"Page","url":"http://localhost:50027/leaves","what":"a message of another page had no turn yet, and the page hears it"}
    [host] @PAGEGONE {"url":"http://localhost:50027/leaves","why":"it broke the conversation: Request(Request(27))"}
FAIL --seed 55 --changes 202.6.10943115,184.6.13488179,125.6.14194504,29.6.4955694,35.6.7302163,8.6.3053264,20.6.6454827,141.6.9343374,30.6.10781528,335.6.4439699,27.6.15788778,54.6.5732843,223.6.941535,265.6.10960309,5.6.10939653,111.6.6825214,0.6.4367574,49.6.4265547,176.6.4851567,28.6.5040785: Changes([(202, Byte, 10943115), (184, Byte, 13488179), (125, Byte, 14194504), (29, Byte, 4955694), (35, Byte, 7302163), (8, Byte, 3053264), (20, Byte, 6454827), (141, Byte, 9343374), (30, Byte, 10781528), (335, Byte, 4439699), (27, Byte, 15788778), (54, Byte, 5732843), (223, Byte, 941535), (265, Byte, 10960309), (5, Byte, 10939653), (111, Byte, 6825214), (0, Byte, 4367574), (49, Byte, 4265547), (176, Byte, 4851567), (28, Byte, 5040785)]): it does not end
    [host] @SEED {"computedType":"text/html","seed":"http://localhost:50298/","status":200,"url":"http://localhost:50298/"}
    [host] @SOLVING {"solved":true,"url":"http://localhost:50298/"}
    @PROCESS {"role":"fonts","zone_pid":19207,"pids":[19211]}
    [host] @PAGEGONE {"url":"http://localhost:50298/","why":"it broke the conversation: Request(Request(167772162))"}
    [host] @SOLVERGONE {"url":"http://localhost:50298/","why":"it broke the conversation: Request(Request(167772162))"}
    @ENDED {"role":"fonts","zone_pid":19207,"pids":[19211],"exit":"code","status":0}
    [host] @FONTS {"files":374,"fonts":2610,"read":374,"refused":[],"skipped":4}
    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
60 runs from the seed 1 on, 4 failed

thread 'main' (31348) panicked at renderer_process/../testing/native/changed_words.rs:743:5:
each failure above says what is not well
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
error: test failed, to rerun pass `-p apiclient-renderer-process --test changed_words`
```
ran:
```
     Running unittests src/lib.rs (target/debug/build/apiclient-renderer-process/03bc5878eac41549/out/apiclient_renderer_process-03bc5878eac41549)
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
     Running unittests src/main.rs (target/debug/build/apiclient-renderer-process/06145c60a8f32350/out/apiclient_renderer_process-06145c60a8f32350)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/changed_words.rs (target/debug/build/apiclient-renderer-process/fbaf5fbb3cd5590b/out/changed_words-fbaf5fbb3cd5590b)
```
reasons:
```
118-    [host] @PANELREFUSED {"intent":"Tab(Findings)","why":"the panel showed that tab"}
119-60 runs from the seed 1 on, 4 failed
120-
121:thread 'main' (31348) panicked at renderer_process/../testing/native/changed_words.rs:743:5:
122-each failure above says what is not well
123-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
124:error: test failed, to rerun pass `-p apiclient-renderer-process --test changed_words`
```

## page alone
command: bash -c node tools/host_build.mjs dev && node testing/page_alone_native.mjs --host out/apiclient-host
exit: 1
seconds: 68
```
[host-build] cargo build -p apiclient-host -p apiclient-net-process -p apiclient-renderer-process
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
   Compiling apiclient-renderer-process v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer_process)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
    Finished `dev` profile [optimized] target(s) in 35.99s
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
