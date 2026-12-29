# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: 99633f570512ae378b3473882dd4579db4c8901b
run: https://github.com/NDevTK/APIClient/actions/runs/52442753180 attempt 1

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
seconds: 7
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
    Checking apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
    Checking apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 6.24s
```

## windows
command: env cargo test --locked -p apiclient-window --test system
exit: 0
seconds: 23
```
  Downloaded core-graphics-types v0.1.3
  Downloaded foreign-types-macros v0.2.4
  Downloaded cfg_aliases v0.2.2
  Downloaded objc2-encode v4.1.0
  Downloaded core-graphics v0.23.2
  Downloaded dispatch v0.2.0
  Downloaded objc2-core-data v0.2.2
  Downloaded objc2-core-image v0.2.2
  Downloaded objc2-quartz-core v0.2.2
  Downloaded core-foundation-sys v0.8.7
  Downloaded objc2-quartz-core v0.3.2
  Downloaded pin-project-lite v0.2.18
  Downloaded bitflags v1.3.2
  Downloaded dpi v0.1.2
  Downloaded raw-window-handle v0.6.2
  Downloaded unicode-ident v1.0.27
  Downloaded bitflags v2.13.2
  Downloaded dispatch2 v0.3.1
  Downloaded proc-macro2 v1.0.107
  Downloaded softbuffer v0.4.8
  Downloaded tracing-core v0.1.36
  Downloaded serde_core v1.0.229
  Downloaded serde v1.0.229
  Downloaded objc2-core-graphics v0.3.2
  Downloaded objc2-core-foundation v0.3.2
  Downloaded objc2 v0.5.3
  Downloaded objc2-foundation v0.2.2
  Downloaded objc2 v0.6.5
  Downloaded syn v3.0.10
  Downloaded objc2-foundation v0.3.2
  Downloaded tracing v0.1.44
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
   Compiling block2 v0.5.1
   Compiling core-foundation v0.9.4
   Compiling tracing-core v0.1.36
   Compiling cfg_aliases v0.2.2
   Compiling pin-project-lite v0.2.18
   Compiling foreign-types-shared v0.3.1
   Compiling foreign-types-macros v0.2.4
   Compiling dispatch v0.2.0
   Compiling bitflags v1.3.2
   Compiling objc2-foundation v0.2.2
   Compiling core-graphics-types v0.1.3
   Compiling tracing v0.1.44
   Compiling foreign-types v0.5.0
   Compiling winit v0.30.12
   Compiling objc2-foundation v0.3.2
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
    Finished `test` profile [optimized] target(s) in 19.98s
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
seconds: 15
```
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 2.57s
     Running `target/debug/examples/sandbox_probe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
pump: who is always due hears its peers	Some(Some(Peer(0, Bytes([104, 101, 108, 108, 111]))))	Some(Some(Due))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: the terminal that the host writes to is not read	Some(10)	Some(11)	holds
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
seconds: 36
```
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[2842]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[2842],"exit":"code","status":0}
ok    too-long: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-too-long-2827/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":2827,"pids":[2841],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[2843]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[2843],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[2844]}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[2845]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[2845],"exit":"code","status":0}
ok    another-form: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-form-2827/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":2827,"pids":[2844],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[2846]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[2847]}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[2848]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[2848],"exit":"code","status":0}
ok    a-part: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-a-part-2827/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":2827,"pids":[2847],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[2849]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[2849],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[2850]}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[2851]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[2851],"exit":"code","status":0}
ok    another-file: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-file-2827/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":2827,"pids":[2850],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[2852]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[2852],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3017]}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3018]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[3018],"exit":"code","status":0}
ok    without-end: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-without-end-2827/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":2827,"pids":[3017],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3019]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3020]}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3021]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[3021],"exit":"code","status":0}
ok    ends: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-ends-2827/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":2827,"pids":[3020],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3022]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[3022],"exit":"code","status":101}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3023]}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3024]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[3024],"exit":"code","status":0}
ok    killed: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-killed-2827/fonts/b.ttf: the font process ended (Code(101))
@ENDED {"role":"fonts","zone_pid":2827,"pids":[3023],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3025]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[3025],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3208]}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3209]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[3209],"exit":"code","status":0}
ok    silent: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-silent-2827/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":2827,"pids":[3208],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2827,"pids":[3210]}
@ENDED {"role":"fonts","zone_pid":2827,"pids":[3210],"exit":"code","status":0}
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
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
     Running ../../testing/native/font_process.rs (target/debug/build/apiclient-fonts/8adf2890120c893b/out/font_process-8adf2890120c893b)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 0
seconds: 11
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
test bn::bn_test::mod_exp_test_vectors ... ok
test ec::ec_test::malformed_points_are_refused ... ok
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

test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.23s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/build/crypto/0f68997b5ce90f7d/out/crypto-0f68997b5ce90f7d)
test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.23s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 2
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 1.42s
     Running `target/debug/examples/hostile_engine`
/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/hostile-engine-3452/victim: replacing existing signature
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

## read-only memory
command: cargo run --locked -p apiclient-sandbox --example read_only_memory
exit: 1
seconds: 2
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 0.80s
     Running `target/debug/examples/read_only_memory`
it is read as it was written	false
a write to what it reads	 Code(101)	alone: signal: 10 (SIGBUS)	writable: done	REFUSED
what it reads made writable	 Code(101)	alone: refused 13	writable: done	REFUSED
a view of it for writing	 Code(101)	alone: refused 1	writable: done	REFUSED
a write by its descriptor	 Code(101)	alone: refused 9	writable: done	REFUSED
a descriptor of it that may write	 Code(101)	alone: refused 9	writable: done	REFUSED
whoever may use it written anew	 Code(101)	alone: refused 9	writable: done	REFUSED
cut to nothing	 Code(101)	alone: refused 22	writable: done	REFUSED
```
ran:
```
     Running `target/debug/examples/read_only_memory`
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## renderer process
command: bash -c cargo build --locked -p apiclient-host -p apiclient-net-process \
  && cargo test --locked -p apiclient-renderer-process
exit: 101
seconds: 487
```
   Compiling renderer-base v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/base)
   Compiling renderer-locale v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/locale)
   Compiling renderer-regexp v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/regexp)
   Compiling renderer-content v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/content)
   Compiling renderer-compile v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/compile)
   Compiling renderer-temporal v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/temporal)
   Compiling renderer-wasm v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/wasm)
   Compiling renderer-js v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/js)
   Compiling renderer-idl v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/idl)
   Compiling audio v0.0.0 (/Users/runner/work/APIClient/APIClient/audio)
   Compiling renderer-string-domain v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/string_domain)
   Compiling renderer-dom v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/dom)
   Compiling zmij v1.0.23
   Compiling renderer-css v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/css)
   Compiling renderer-html v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/html)
   Compiling renderer-layout v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/layout)
   Compiling renderer-svg v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/svg)
   Compiling renderer-canvas v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/canvas)
   Compiling renderer-faces v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/faces)
   Compiling renderer-xml v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/xml)
   Compiling renderer-web v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/web)
   Compiling renderer-paint v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/paint)
   Compiling serde_core v1.0.229
   Compiling apiclient-images v0.0.0 (/Users/runner/work/APIClient/APIClient/host/images)
   Compiling serde_json v1.0.154
   Compiling media v0.0.0 (/Users/runner/work/APIClient/APIClient/media)
   Compiling memchr v2.8.3
   Compiling itoa v1.0.19
   Compiling renderer-page v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/page)
   Compiling renderer-solver v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/solver)
   Compiling apiclient-renderer-process v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer_process)
    Finished `test` profile [optimized] target(s) in 3m 09s
     Running unittests src/lib.rs (target/debug/build/apiclient-renderer-process/a3bb525ab969f6ef/out/apiclient_renderer_process-a3bb525ab969f6ef)

running 11 tests
test hands::tests::each_piece_is_done_once ... ok
test images::tests::a_picture_is_turned_as_its_file_says ... ok
test layers::tests::a_frame_of_another_renderer_is_a_layer_of_its_own ... ok
test layers::tests::a_group_with_a_frame_is_as_many_layers ... ok
test layers::tests::what_is_too_much_for_the_window_is_drawn_into_one_picture ... ok
test layers::tests::what_scrolls_and_what_turns_have_layers_of_their_own ... ok
test layers::tests::what_stands_still_is_a_layer_of_its_own ... ok
test sockets::tests::a_long_message_waits_for_room ... ok
test images::tests::a_file_that_was_made_has_its_pixels ... ok
test vectors::tests::a_drawing_stands_in_the_place_of_its_image ... ok
test vectors::tests::a_fragment_names_what_is_seen ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s

     Running unittests src/main.rs (target/debug/build/apiclient-renderer-process/203cfcf87f9ba2ad/out/apiclient_renderer_process-203cfcf87f9ba2ad)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/changed_words.rs (target/debug/build/apiclient-renderer-process/356a8d0d7b0272bf/out/changed_words-356a8d0d7b0272bf)
FAIL --seed 10 --changes 16.2.13209981,40.0.4842345,22.1.3739984: Changes([(16, Later, 13209981), (40, Drops, 4842345), (22, Twice, 3739984)]): it does not end
    [host] @OWNGONE {"url":"https://panel.invalid/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
    @PROCESS {"role":"fonts","zone_pid":9747,"pids":[9752]}
    [host] @RENDERER {"isVisit":true,"pids":[9758],"url":"https://panel.invalid/"}
    [host] @PAGEGONE {"url":"http://localhost:49211/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
    [host] @SOLVERGONE {"url":"http://localhost:49211/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
    [host] @OWNGONE {"url":"https://panel.invalid/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
    @ENDED {"role":"fonts","zone_pid":9747,"pids":[9752],"exit":"code","status":0}
    [host] @FONTS {"files":374,"fonts":2610,"read":374,"refused":[],"skipped":4}
FAIL --seed 25 --changes 9.3.7743882,146.5.10976571,395.3.12869255: Changes([(9, Behind, 7743882), (146, Document, 10976571), (395, Behind, 12869255)]): it does not end
    [host] @OWNGONE {"url":"https://panel.invalid/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
    [host] @RENDERER {"isVisit":true,"pids":[12340],"url":"https://panel.invalid/"}
    [host] @OWNGONE {"url":"https://panel.invalid/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
    [host] @RENDERER {"isVisit":true,"pids":[12341],"url":"https://panel.invalid/"}
    [host] @OWNGONE {"url":"https://panel.invalid/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
    @PROCESS {"role":"fonts","zone_pid":12329,"pids":[12335]}
    @ENDED {"role":"fonts","zone_pid":12329,"pids":[12335],"exit":"code","status":0}
    [host] @FONTS {"files":374,"fonts":2610,"read":374,"refused":[],"skipped":4}
60 runs from the seed 1 on, 2 failed

thread 'main' (31915) panicked at renderer_process/../testing/native/changed_words.rs:788:5:
each failure above says what is not well
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
error: test failed, to rerun pass `-p apiclient-renderer-process --test changed_words`
```
ran:
```
     Running unittests src/lib.rs (target/debug/build/apiclient-renderer-process/a3bb525ab969f6ef/out/apiclient_renderer_process-a3bb525ab969f6ef)
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
     Running unittests src/main.rs (target/debug/build/apiclient-renderer-process/203cfcf87f9ba2ad/out/apiclient_renderer_process-203cfcf87f9ba2ad)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/changed_words.rs (target/debug/build/apiclient-renderer-process/356a8d0d7b0272bf/out/changed_words-356a8d0d7b0272bf)
```
reasons:
```
83-
84-     Running ../testing/native/changed_words.rs (target/debug/build/apiclient-renderer-process/356a8d0d7b0272bf/out/changed_words-356a8d0d7b0272bf)
85-FAIL --seed 10 --changes 16.2.13209981,40.0.4842345,22.1.3739984: Changes([(16, Later, 13209981), (40, Drops, 4842345), (22, Twice, 3739984)]): it does not end
86:    [host] @OWNGONE {"url":"https://panel.invalid/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
87-    @PROCESS {"role":"fonts","zone_pid":9747,"pids":[9752]}
88-    [host] @RENDERER {"isVisit":true,"pids":[9758],"url":"https://panel.invalid/"}
89:    [host] @PAGEGONE {"url":"http://localhost:49211/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
90:    [host] @SOLVERGONE {"url":"http://localhost:49211/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
91:    [host] @OWNGONE {"url":"https://panel.invalid/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
92-    @ENDED {"role":"fonts","zone_pid":9747,"pids":[9752],"exit":"code","status":0}
93-    [host] @FONTS {"files":374,"fonts":2610,"read":374,"refused":[],"skipped":4}
94-FAIL --seed 25 --changes 9.3.7743882,146.5.10976571,395.3.12869255: Changes([(9, Behind, 7743882), (146, Document, 10976571), (395, Behind, 12869255)]): it does not end
95:    [host] @OWNGONE {"url":"https://panel.invalid/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
96-    [host] @RENDERER {"isVisit":true,"pids":[12340],"url":"https://panel.invalid/"}
97:    [host] @OWNGONE {"url":"https://panel.invalid/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
98-    [host] @RENDERER {"isVisit":true,"pids":[12341],"url":"https://panel.invalid/"}
99:    [host] @OWNGONE {"url":"https://panel.invalid/","why":"it crashed: panicked at renderer_process/src/lib.rs:98:14:\nthe channel is read: Os { code: 1, kind: PermissionDenied, message: \"Operation not permitted\" }"}
100-    @PROCESS {"role":"fonts","zone_pid":12329,"pids":[12335]}
101-    @ENDED {"role":"fonts","zone_pid":12329,"pids":[12335],"exit":"code","status":0}
102-    [host] @FONTS {"files":374,"fonts":2610,"read":374,"refused":[],"skipped":4}
103-60 runs from the seed 1 on, 2 failed
104-
105:thread 'main' (31915) panicked at renderer_process/../testing/native/changed_words.rs:788:5:
106-each failure above says what is not well
107-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
108:error: test failed, to rerun pass `-p apiclient-renderer-process --test changed_words`
```

## page alone
command: bash -c node tools/host_build.mjs dev && node testing/page_alone_native.mjs --host out/apiclient-host
exit: 1
seconds: 79
```
[host-build] cargo build -p apiclient-host -p apiclient-net-process -p apiclient-renderer-process
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
   Compiling apiclient-renderer-process v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer_process)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
    Finished `dev` profile [optimized] target(s) in 46.13s
/Users/runner/work/APIClient/APIClient/out/apiclient-host
/Users/runner/work/APIClient/APIClient/out/apiclient-net-process
/Users/runner/work/APIClient/APIClient/out/apiclient-renderer-process
  FAIL the page is shown and scrolled while the solver works (0 killed, gone: SOLVERGONE and PAGEGONE and OWNGONE, colour ffffff, status 0)
  FAIL the solver finds what a reply of the visit leads to, and the server is asked once (0 asked)
  FAIL the solver yields to the page ({"visit":null,"solver":null})
  FAIL with the solver killed, the page is still there (0 killed, gone: SOLVERGONE and PAGEGONE and OWNGONE, colour ffffff, status 0)
  FAIL with the page killed, the window says so and the solver goes on (0 killed, gone: SOLVERGONE and PAGEGONE and OWNGONE, colour ffffff, status 0)
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 3
