# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: f1f61e49bc7cbd86b405648533cd793bcc6ed6f4
run: https://github.com/NDevTK/APIClient/actions/runs/52029019212 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 0
```
rustc 1.101.0 (4fe83d837 2026-12-22)
binary: rustc
commit-hash: 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25
commit-date: 2026-12-22
host: x86_64-unknown-linux-gnu
release: 1.101.0
LLVM version: 23.1.8
```

## clippy (probe)
command: cargo clippy --locked -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 101
seconds: 2
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
    Checking apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
    Checking apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
error[E0308]: mismatched types
  --> host/sandbox/../../testing/native/hostile_engine/linux.rs:56:31
   |
56 |   const ALLOWED: [c_long; 23] = [
   |  ________________------------___^
   | |                |
   | |                expected because of the type of the constant
57 | |     libc::SYS_close,
58 | |     libc::SYS_brk,
59 | |     libc::SYS_munmap,
...  |
81 | |     libc::SYS_openat,
82 | | ];
   | |_^ expected an array with a size of 23, found one with a size of 24
   |
help: consider specifying the actual array length
   |
56 - const ALLOWED: [c_long; 23] = [
56 + const ALLOWED: [c_long; 24] = [
   |

For more information about this error, try `rustc --explain E0308`.
error: could not compile `apiclient-sandbox` (example "hostile_engine") due to 1 previous error
```
reasons:
```
4-   Compiling libc v0.2.191
5-    Checking apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
6-    Checking apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
7:error[E0308]: mismatched types
8-  --> host/sandbox/../../testing/native/hostile_engine/linux.rs:56:31
9-   |
10-56 |   const ALLOWED: [c_long; 23] = [
11-   |  ________________------------___^
12-   | |                |
13-   | |                expected because of the type of the constant
14-57 | |     libc::SYS_close,
15-58 | |     libc::SYS_brk,
16-59 | |     libc::SYS_munmap,
17-...  |
18-81 | |     libc::SYS_openat,
19-82 | | ];
20-   | |_^ expected an array with a size of 23, found one with a size of 24
21-   |
22-help: consider specifying the actual array length
23-   |
24-56 - const ALLOWED: [c_long; 23] = [
25-56 + const ALLOWED: [c_long; 24] = [
26-   |
27-
28-For more information about this error, try `rustc --explain E0308`.
29:error: could not compile `apiclient-sandbox` (example "hostile_engine") due to 1 previous error
```

## apparmor profile
command: sudo bash host/sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/target/debug/** /home/runner/work/APIClient/APIClient/out/**
exit: 0
seconds: 0
```
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 10
```
   Compiling libc v0.2.191
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 1.95s
     Running `target/debug/examples/sandbox_probe`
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
renderer role sealed: exec	Terminated(31)	Code(0)	holds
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
     Running `target/debug/examples/sandbox_probe`
```

## font process
command: cargo test --locked -p apiclient-fonts --no-fail-fast
exit: 0
seconds: 55
```
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8211,8212]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8211,8212],"exit":"code","status":0}
ok    too-long: /tmp/fonts-too-long-8183/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8209,8210],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8213,8214]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8213,8214],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8215,8216]}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8217,8218]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8217,8218],"exit":"code","status":0}
ok    another-form: /tmp/fonts-another-form-8183/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8215,8216],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8219,8220]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8219,8220],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8221,8222]}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8223,8224]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8223,8224],"exit":"code","status":0}
ok    a-part: /tmp/fonts-a-part-8183/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8221,8222],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8225,8226]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8225,8226],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8227,8228]}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8229,8230]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8229,8230],"exit":"code","status":0}
ok    another-file: /tmp/fonts-another-file-8183/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8227,8228],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8231,8232]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8231,8232],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8239,8240]}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8241,8242]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8241,8242],"exit":"code","status":0}
ok    without-end: /tmp/fonts-without-end-8183/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8239,8240],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8243,8244]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8243],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8245,8246]}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8247,8248]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8247,8248],"exit":"code","status":0}
ok    ends: /tmp/fonts-ends-8183/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8245,8246],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8249,8250]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8249],"exit":"terminated","status":9}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8251,8252]}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8253,8254]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8253,8254],"exit":"code","status":0}
ok    killed: /tmp/fonts-killed-8183/fonts/b.ttf: the font process ended (Terminated(9))
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8251,8252],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8255,8256]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8255,8256],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8260,8261]}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8262,8263]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8262,8263],"exit":"code","status":0}
ok    silent: /tmp/fonts-silent-8183/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8260,8261],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8183,"pids":[8264,8265]}
@ENDED {"role":"fonts","zone_pid":8183,"pids":[8264,8265],"exit":"code","status":0}
ok    the machine: Made { files: 53, read: 53, skipped: 0, fonts: 53, unread: [], refused: [] }
      Generic { kind: Standard, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(393692) bytes
      Generic { kind: Serif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(393692) bytes
      Generic { kind: SansSerif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(1), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(410820) bytes
      Generic { kind: Monospace, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(2), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(343140) bytes
      Generic { kind: SystemUi, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 1046, language: Str("ru") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 1576, language: Str("ar") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 1488, language: Str("he") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 3585, language: Str("th") }: None, None bytes
      Character { character: 2325, language: Str("hi") }: None, None bytes
      Character { character: 19968, language: Str("ja") }: None, None bytes
      Character { character: 19968, language: Str("zh-CN") }: None, None bytes
      Character { character: 19968, language: Str("zh-TW") }: None, None bytes
      Character { character: 44032, language: Str("ko") }: None, None bytes
      Character { character: 8704, language: Str("en") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 128512, language: Str("en") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 128512, language: Str("und-Zsye") }: Some(Font { file: File(4), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(11020136) bytes
font_process: every row holds
   Doc-tests apiclient_fonts

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/build/apiclient-fonts/31100b8b01a299e6/out/apiclient_fonts-31100b8b01a299e6)
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 24.83s
     Running ../../testing/native/font_process.rs (target/debug/build/apiclient-fonts/b2f8c43e3bb9d8b1/out/font_process-b2f8c43e3bb9d8b1)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 0
seconds: 7
```
test curve25519::curve25519::tests::public_from_private_is_the_ladder_on_the_base_point ... ok
test curve25519::ed25519::tests::a_key_off_the_curve_is_refused ... ok
test curve25519::ed25519::tests::a_scalar_past_the_order_is_refused ... ok
test curve25519::ed25519::tests::rfc_8032 ... ok
test curve25519::ed25519::tests::scalars ... ok
test digest::tests::a_hash_goes_on_from_its_state ... ok
test digest::tests::sizes_and_abc ... ok
test digest::tests::the_portable_compressions_give_the_standard_s_digests ... ok
test curve25519::ed25519::tests::a_changed_signature_key_or_message_is_refused ... ok
test ec::ec_test::malformed_points_are_refused ... ok
test curve25519::curve25519::tests::iterated ... ok
test bn::bn_test::mod_exp_test_vectors ... ok
test ec::ec_test::ecdh ... ok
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
test ecdsa::ecdsa_test::verify_vectors ... ok
test rsa::rsa_test::keys_that_do_not_hold_are_refused ... ok
test rsa::rsa_test::oaep_known_answers_and_round_trips ... ok
test rsa::rsa_test::test_decrypt ... ok
test rsa::rsa_test::verify ... ok
test rsa::rsa_test::keys_are_generated ... ok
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
test sha::tests::digest_test_vectors ... ok
test ecdsa::ecdsa_test::sign_vectors ... ok
test ec::ec_test::scalar_base_mult ... ok

test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.03s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/build/crypto/3ae43a0ebacbf5eb/out/crypto-3ae43a0ebacbf5eb)
test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.03s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 101
seconds: 0
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
error[E0308]: mismatched types
  --> host/sandbox/../../testing/native/hostile_engine/linux.rs:56:31
   |
56 |   const ALLOWED: [c_long; 23] = [
   |  ________________------------___^
   | |                |
   | |                expected because of the type of the constant
57 | |     libc::SYS_close,
58 | |     libc::SYS_brk,
59 | |     libc::SYS_munmap,
...  |
81 | |     libc::SYS_openat,
82 | | ];
   | |_^ expected an array with a size of 23, found one with a size of 24
   |
help: consider specifying the actual array length
   |
56 - const ALLOWED: [c_long; 23] = [
56 + const ALLOWED: [c_long; 24] = [
   |

For more information about this error, try `rustc --explain E0308`.
error: could not compile `apiclient-sandbox` (example "hostile_engine") due to 1 previous error
```
reasons:
```
1-   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
2:error[E0308]: mismatched types
3-  --> host/sandbox/../../testing/native/hostile_engine/linux.rs:56:31
4-   |
5-56 |   const ALLOWED: [c_long; 23] = [
6-   |  ________________------------___^
7-   | |                |
8-   | |                expected because of the type of the constant
9-57 | |     libc::SYS_close,
10-58 | |     libc::SYS_brk,
11-59 | |     libc::SYS_munmap,
12-...  |
13-81 | |     libc::SYS_openat,
14-82 | | ];
15-   | |_^ expected an array with a size of 23, found one with a size of 24
16-   |
17-help: consider specifying the actual array length
18-   |
19-56 - const ALLOWED: [c_long; 23] = [
20-56 + const ALLOWED: [c_long; 24] = [
21-   |
22-
23-For more information about this error, try `rustc --explain E0308`.
24:error: could not compile `apiclient-sandbox` (example "hostile_engine") due to 1 previous error
```

