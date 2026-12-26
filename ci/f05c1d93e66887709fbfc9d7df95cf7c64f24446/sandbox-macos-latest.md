# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: f05c1d93e66887709fbfc9d7df95cf7c64f24446
run: https://github.com/NDevTK/APIClient/actions/runs/52027117725 attempt 1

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
seconds: 4
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
    Checking apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
    Checking apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 3.93s
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 11
```
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling libc v0.2.191
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 1.89s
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
seconds: 30
```
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[1981]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[1981],"exit":"code","status":0}
ok    too-long: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-too-long-1967/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":1967,"pids":[1980],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[1982]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[1982],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[1983]}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[1984]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[1984],"exit":"code","status":0}
ok    another-form: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-form-1967/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":1967,"pids":[1983],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[1985]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[1986]}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[1987]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[1987],"exit":"code","status":0}
ok    a-part: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-a-part-1967/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":1967,"pids":[1986],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[1988]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[1988],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[1989]}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[1990]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[1990],"exit":"code","status":0}
ok    another-file: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-file-1967/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":1967,"pids":[1989],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[1991]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[1991],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2090]}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2091]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2091],"exit":"code","status":0}
ok    without-end: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-without-end-1967/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2090],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2092]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2092],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2093]}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2094]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2094],"exit":"code","status":0}
ok    ends: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-ends-1967/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2093],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2095]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2095],"exit":"code","status":101}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2096]}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2097]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2097],"exit":"code","status":0}
ok    killed: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-killed-1967/fonts/b.ttf: the font process ended (Code(101))
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2096],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2098]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2098],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2225]}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2226]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2226],"exit":"code","status":0}
ok    silent: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-silent-1967/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2225],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1967,"pids":[2227]}
@ENDED {"role":"fonts","zone_pid":1967,"pids":[2227],"exit":"code","status":0}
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
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
     Running ../../testing/native/font_process.rs (target/debug/build/apiclient-fonts/8adf2890120c893b/out/font_process-8adf2890120c893b)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 0
seconds: 8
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

test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 0.85s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/build/crypto/0f68997b5ce90f7d/out/crypto-0f68997b5ce90f7d)
test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 0.85s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 2
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 0.56s
     Running `target/debug/examples/hostile_engine`
/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/hostile-engine-2459/victim: replacing existing signature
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
command: cargo test --locked -p apiclient-renderer-process
exit: 0
seconds: 80
```
   Compiling renderer-idl v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/idl)
   Compiling renderer-content v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/content)
   Compiling renderer-compile v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/compile)
   Compiling url v0.0.0 (/Users/runner/work/APIClient/APIClient/url)
   Compiling renderer-js v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/js)
   Compiling fonts v0.0.0 (/Users/runner/work/APIClient/APIClient/fonts)
   Compiling raster v0.0.0 (/Users/runner/work/APIClient/APIClient/raster)
   Compiling renderer-dom v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/dom)
   Compiling renderer-css v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/css)
   Compiling renderer-html v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/html)
   Compiling renderer-layout v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/layout)
   Compiling renderer-faces v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/faces)
   Compiling cookies v0.0.0 (/Users/runner/work/APIClient/APIClient/cookies)
   Compiling renderer-web v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/web)
   Compiling renderer-paint v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/paint)
   Compiling zmij v1.0.23
   Compiling serde_core v1.0.229
   Compiling renderer-string-domain v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/string_domain)
   Compiling apiclient-compression v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compression)
   Compiling serde_json v1.0.154
   Compiling apiclient-images v0.0.0 (/Users/runner/work/APIClient/APIClient/host/images)
   Compiling renderer-page v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/page)
   Compiling renderer-solver v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/solver)
   Compiling memchr v2.8.3
   Compiling itoa v1.0.19
   Compiling media v0.0.0 (/Users/runner/work/APIClient/APIClient/media)
   Compiling apiclient-renderer v0.0.0 (/Users/runner/work/APIClient/APIClient/host/renderer)
   Compiling apiclient-renderer-process v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer_process)
    Finished `test` profile [optimized] target(s) in 1m 02s
     Running unittests src/main.rs (target/debug/build/apiclient-renderer-process/208248ea3bc82257/out/apiclient_renderer_process-208248ea3bc82257)

running 1 test
test images::tests::a_picture_is_turned_as_its_file_says ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/renderer_process.rs (target/debug/build/apiclient-renderer-process/b6c7d41d3326c3be/out/renderer_process-b6c7d41d3326c3be)
unbuilt expression: more steps, [], threw ["SyntaxError: unknown()", "SyntaxError: unknown() a", "SyntaxError: unknown() 0", "SyntaxError: unknown() aa", "SyntaxError: unknown() a0", "TypeError: Cannot read properties of undefined (reading 'apply')", "SyntaxError: unknown() a.", "SyntaxError: unknown() aa0", "SyntaxError: unknown() aaa", "SyntaxError: unknown() a(", "SyntaxError: unknown() a(a"]
found  hash-decoded: List([Open { address: Str("http://page.test/hash-decoded.html?q=1#%3Cscript%3Ealert(1)%3C/script%3E"), name: None, referrer: None }])
found  helper-unchecked: List([Open { address: Str("http://page.test/helper-checked.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
found  helper-name: List([Open { address: Str("http://page.test/helper-sources.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
found  helper-hash: List([Open { address: Str("http://page.test/helper-sources.html?q=1#%3Cscript%3Ealert(2)%3C/script%3E"), name: None, referrer: None }])
unbuilt stored-item: more steps, [], threw []
found  name-attribute: List([Open { address: Str("http://page.test/name-attribute.html?q=1#a"), name: Some(Str("go:\"><script>alert(1)</script>")), referrer: None }])
found  name-write: List([Open { address: Str("http://page.test/name-write.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
unbuilt named-eval: ["an unknown was taken for the text it held: what a function does that is unknown"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-timer: ["an unknown was taken for the text it held: what a function does that is unknown"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-write: ["an unknown was taken for the text it held: what a function does that is unknown"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-assign: ["an unknown was taken for the text it held: what a function does that is unknown"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-called: ["an unknown was taken for the text it held: what a function does that is unknown"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
found  query-decoded: List([Open { address: Str("http://page.test/query-decoded.html?q=%3Cscript%3Ealert(1)%3C/script%3E#a"), name: None, referrer: None }])
unbuilt relay: more steps, ["a message of another page had no turn yet, and the page hears it"], threw []
unbuilt cookie-same-host: more steps, [], threw ["URIError: URI malformed"]
unbuilt cookie-subdomain: more steps, [], threw ["URIError: URI malformed"]
17 visits solved, 7 of 17 stated findings found
breaks honest: heard
breaks long: Bytes(Long { is: 4294967295, most: 54653 })
breaks short: Bytes(Ends)
breaks kind: Bytes(Number { of: "ToHost", is: 250 })
breaks text: Bytes(Text)
breaks count: Bytes(Long { is: 65537, most: 256 })
breaks unknown: Unknown(Document(9))
breaks early: Order(Document(2))
breaks twice: Order(Document(1))
breaks cut: Cut
breaks between: Request(Request(1))
breaks again: Request(Request(1))
breaks beyond: Request(Request(2))
breaks half: Cut
breaks jump: Frame(2)
breaks place: Frame(1)
breaks ahead: Frame(3)
breaks acts: Paths(Document(1))
breaks draws: Paths(Document(1))
breaks forces: Paths(Document(1))
breaks finds: Paths(Document(1))
breaks unopened: Attack(Document(1))
flood gaps: ended behind 571139 messages
flood records: ended behind 849479 messages
renderer_process: every test passed
```
ran:
```
     Running unittests src/main.rs (target/debug/build/apiclient-renderer-process/208248ea3bc82257/out/apiclient_renderer_process-208248ea3bc82257)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/renderer_process.rs (target/debug/build/apiclient-renderer-process/b6c7d41d3326c3be/out/renderer_process-b6c7d41d3326c3be)
```

## page alone
command: bash -c node tools/host_build.mjs dev && node testing/page_alone_native.mjs --host out/apiclient-host
exit: 0
seconds: 71
```
  Downloaded syn v3.0.10
  Downloaded dispatch2 v0.3.1
  Downloaded objc2-core-graphics v0.3.2
  Downloaded cursor-icon v1.2.0
  Downloaded objc2-foundation v0.2.2
  Downloaded pin-project-lite v0.2.18
  Downloaded objc2-foundation v0.3.2
  Downloaded tracing v0.1.44
  Downloaded winit v0.30.12
  Downloaded objc2-core-image v0.2.2
  Downloaded softbuffer v0.4.8
  Downloaded objc-sys v0.3.5
  Downloaded objc2 v0.6.5
  Downloaded proc-macro2 v1.0.107
  Downloaded foreign-types-macros v0.2.4
  Downloaded dpi v0.1.2
  Downloaded core-graphics v0.23.2
  Downloaded serde v1.0.229
  Downloaded objc2-core-foundation v0.3.2
  Downloaded objc2 v0.5.3
  Downloaded core-foundation-sys v0.8.7
  Downloaded objc2-metal v0.2.2
  Downloaded objc2-app-kit v0.2.2
  Downloaded quote v1.0.47
   Compiling objc2-encode v4.1.0
   Compiling proc-macro2 v1.0.107
   Compiling bitflags v2.13.2
   Compiling quote v1.0.47
   Compiling unicode-ident v1.0.27
   Compiling objc-sys v0.3.5
   Compiling objc2 v0.6.5
   Compiling objc2 v0.5.3
   Compiling syn v3.0.10
   Compiling objc2-core-foundation v0.3.2
   Compiling core-foundation-sys v0.8.7
   Compiling public_suffix v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling core-foundation v0.9.4
   Compiling block2 v0.5.1
   Compiling cfg_aliases v0.2.2
   Compiling bitflags v1.3.2
   Compiling tracing-core v0.1.36
   Compiling pin-project-lite v0.2.18
   Compiling dispatch v0.2.0
   Compiling foreign-types-shared v0.3.1
   Compiling tracing v0.1.44
   Compiling objc2-foundation v0.2.2
   Compiling core-graphics-types v0.1.3
   Compiling foreign-types-macros v0.2.4
   Compiling winit v0.30.12
   Compiling objc2-foundation v0.3.2
   Compiling foreign-types v0.5.0
   Compiling apiclient-net-stack v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_stack)
   Compiling raw-window-handle v0.6.2
   Compiling objc2-quartz-core v0.3.2
   Compiling core-graphics v0.23.2
   Compiling objc2-app-kit v0.2.2
   Compiling objc2-core-graphics v0.3.2
   Compiling smol_str v0.2.2
   Compiling dpi v0.1.2
   Compiling cursor-icon v1.2.0
   Compiling softbuffer v0.4.8
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling apiclient-renderer-process v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer_process)
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
    Finished `dev` profile [optimized] target(s) in 41.74s
/Users/runner/work/APIClient/APIClient/out/apiclient-host
/Users/runner/work/APIClient/APIClient/out/apiclient-net-process
/Users/runner/work/APIClient/APIClient/out/apiclient-renderer-process
  PASS the page is shown and scrolled while the solver works (0 killed, gone: none, colour 00c800, status 0)
  PASS the solver finds what a reply of the visit leads to, and the server is asked once (1 asked)
  PASS with the solver killed, the page is still there (1 killed, gone: SOLVERGONE, colour 00c800, status 0)
  PASS with the page killed, the window says so and the solver goes on (1 killed, gone: PAGEGONE, colour ffffff, status 0)
```

red steps: 0
