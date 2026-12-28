# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 08560b5ffb3890e7d7946b042bddc6f3603fd7f3
run: https://github.com/NDevTK/APIClient/actions/runs/52250283349 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 1
```
rustc 1.101.0 (4fe83d837 2026-12-22)
binary: rustc
commit-hash: 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25
commit-date: 2026-12-22
host: x86_64-pc-windows-msvc
release: 1.101.0
LLVM version: 23.1.8
```

## clippy (probe)
command: cargo clippy --locked -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 10
```
    Updating crates.io index
 Downloading crates ...
  Downloaded windows-link v0.2.1
  Downloaded windows-sys v0.61.2
    Checking windows-link v0.2.1
    Checking crypto v0.0.0 (D:\a\APIClient\APIClient\crypto)
    Checking apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
    Checking windows-sys v0.61.2
    Checking apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `dev` profile [optimized] target(s) in 8.27s
```

## windows
command: cargo test --locked -p apiclient-window --test system
exit: 0
seconds: 20
```
 Downloading crates ...
  Downloaded cfg_aliases v0.2.2
  Downloaded tracing-core v0.1.36
  Downloaded smol_str v0.2.2
  Downloaded windows-targets v0.52.6
  Downloaded cursor-icon v1.2.0
  Downloaded pin-project-lite v0.2.18
  Downloaded dpi v0.1.2
  Downloaded raw-window-handle v0.6.2
  Downloaded softbuffer v0.4.8
  Downloaded bitflags v2.13.2
  Downloaded serde_core v1.0.229
  Downloaded serde v1.0.229
  Downloaded unicode-segmentation v1.13.3
  Downloaded tracing v0.1.44
  Downloaded winit v0.30.12
  Downloaded windows_x86_64_msvc v0.52.6
  Downloaded windows-sys v0.52.0
   Compiling windows_x86_64_msvc v0.52.6
   Compiling pin-project-lite v0.2.18
   Compiling cfg_aliases v0.2.2
   Compiling tracing-core v0.1.36
   Compiling winit v0.30.12
   Compiling windows-link v0.2.1
   Compiling raw-window-handle v0.6.2
   Compiling tracing v0.1.44
   Compiling windows-sys v0.61.2
   Compiling bitflags v2.13.2
   Compiling unicode-segmentation v1.13.3
   Compiling dpi v0.1.2
   Compiling cursor-icon v1.2.0
   Compiling smol_str v0.2.2
   Compiling softbuffer v0.4.8
   Compiling windows-targets v0.52.6
   Compiling windows-sys v0.52.0
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
    Finished `test` profile [optimized] target(s) in 11.90s
     Running tests\system.rs (target\debug\build\apiclient-window/a2a16c47ceef7b29\out\system-a2a16c47ceef7b29.exe)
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
     Running tests\system.rs (target\debug\build\apiclient-window/a2a16c47ceef7b29\out\system-a2a16c47ceef7b29.exe)
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 19
```
   Compiling windows-sys v0.61.2
   Compiling crypto v0.0.0 (D:\a\APIClient\APIClient\crypto)
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `dev` profile [optimized] target(s) in 10.98s
     Running `target\debug\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=10013", Some(Ended(Code(0))), "ok")	"ok"	holds
renderer role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("0|5", Code(0))	0	holds
lockdown token: a file Users may read	("5", Code(0))	"0"	holds
win32k lockdown: user32.dll does not load	("1114", Code(0))	("0", Code(0))	holds
alternate desktop	("sbox_alternate_desktop_0x1A90|sbox_alternate_desktop_0x1A90", Code(0))	"Default"	holds
untrusted integrity: a write to an object labelled low	("5", "0")	"0"	holds
lockdown default DACL: a new object grants the logon session nothing	"0"	1	holds
handle closer: handles the program started with	"[0, 0, 0]"	("[1, 1, 1]", "DeviceApi=0 KsecDD=0 counters=0x0")	holds
component filter: a transaction manager	("5", "5")	0	holds
DLL search: a file beside the program	"193,2"	193	holds
job memory limit: the network role commits 5 GiB	"1455"	("0", 0)	holds
mitigation: legacy extension points	('1', '1')	'0'	holds
mitigation: fonts not the system's	('1', '1')	'0'	holds
mitigation: images on a remote share	('1', '1')	'0'	holds
mitigation: images labelled low	('1', '1')	'0'	holds
mitigation: images Microsoft did not sign	('1', '1')	'0'	holds
mitigation: file system control calls	('1', '1')	'0'	holds
mitigation: indirect branch prediction	('1', '1')	'0'	holds
mitigation: strict handle checks	('1', '1')	'0'	holds
mitigation: dynamic code	('1', '1')	'0'	holds
AppContainer: a file granted to the network role's package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
low-privilege AppContainer: a file granted to every app package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
```
ran:
```
     Running `target\debug\examples\sandbox_probe.exe`
```

## font process
command: cargo test --locked -p apiclient-fonts --no-fail-fast
exit: 0
seconds: 39
```
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[10224]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[10224],"exit":"code","status":0}
ok    garbage: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-garbage-6020\fonts\b.ttf: the font process said what is no message: Long { is: 4294967295, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":6020,"pids":[7640],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[5012]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[5012],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[8200]}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[7068]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[7068],"exit":"code","status":0}
ok    too-long: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-too-long-6020\fonts\b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":6020,"pids":[8200],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[5376]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[5376],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[2180]}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[2780]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[2780],"exit":"code","status":0}
ok    another-form: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-form-6020\fonts\b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":6020,"pids":[2180],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[2896]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[2896],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[8432]}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[6872]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[6872],"exit":"code","status":0}
ok    a-part: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-a-part-6020\fonts\b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":6020,"pids":[8432],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[10096]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[10096],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[5808]}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[5576]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[5576],"exit":"code","status":0}
ok    another-file: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-file-6020\fonts\b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":6020,"pids":[5808],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[8784]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[8784],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[9600]}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[2988]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[2988],"exit":"code","status":0}
ok    without-end: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-without-end-6020\fonts\b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":6020,"pids":[9600],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[3032]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[3032],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[3884]}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[2716]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[2716],"exit":"code","status":0}
ok    ends: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-ends-6020\fonts\b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":6020,"pids":[3884],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[8864]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[8864],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[4956]}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[2928]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[2928],"exit":"code","status":0}
ok    silent: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-silent-6020\fonts\b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":6020,"pids":[4956],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":6020,"pids":[5868]}
@ENDED {"role":"fonts","zone_pid":6020,"pids":[5868],"exit":"code","status":0}
ok    the machine: Made { files: 346, read: 346, skipped: 199, fonts: 248, unread: [], refused: [] }
      Generic { kind: Standard, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1177252) bytes
      Generic { kind: Serif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1177252) bytes
      Generic { kind: SansSerif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(1), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1016724) bytes
      Generic { kind: Monospace, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(2), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(453088) bytes
      Generic { kind: SystemUi, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(959752) bytes
      Character { character: 1046, language: Str("ru") }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1177252) bytes
      Character { character: 1576, language: Str("ar") }: Some(Font { file: File(4), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(948860) bytes
      Character { character: 1488, language: Str("he") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(959752) bytes
      Character { character: 3585, language: Str("th") }: Some(Font { file: File(4), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(948860) bytes
      Character { character: 2325, language: Str("hi") }: Some(Font { file: File(5), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1525908) bytes
      Character { character: 19968, language: Str("ja") }: Some(Font { file: File(6), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(13452840) bytes
      Character { character: 19968, language: Str("zh-CN") }: Some(Font { file: File(7), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(19583608) bytes
      Character { character: 19968, language: Str("zh-TW") }: Some(Font { file: File(8), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(21341848) bytes
      Character { character: 44032, language: Str("ko") }: Some(Font { file: File(9), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(13459196) bytes
      Character { character: 8704, language: Str("en") }: Some(Font { file: File(10), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1574876) bytes
      Character { character: 128512, language: Str("en") }: Some(Font { file: File(11), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(2514056) bytes
      Character { character: 128512, language: Str("und-Zsye") }: Some(Font { file: File(12), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(12450660) bytes
font_process: every row holds
   Doc-tests apiclient_fonts

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src\lib.rs (target\debug\build\apiclient-fonts/22ad6090757cf1de\out\apiclient_fonts-22ad6090757cf1de.exe)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
     Running ..\..\testing\native\font_process.rs (target\debug\build\apiclient-fonts/60e8089a04564f63\out\font_process-60e8089a04564f63.exe)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 0
seconds: 11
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
test sha::tests::digest_test_vectors ... ok
test sha::tests::hardware_paths_agree_with_nohw ... ok
test sha::tests::sha1_transform_is_one_compression ... ok
test rsa::rsa_test::keys_are_generated ... ok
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
test sha::tests::split_updates_agree ... ok
test ecdsa::ecdsa_test::sign_vectors ... ok
test ec::ec_test::scalar_base_mult ... ok

test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.00s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src\lib.rs (target\debug\build\crypto/ab2bf5b34e833109\out\crypto-ab2bf5b34e833109.exe)
test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 3
```
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `dev` profile [optimized] target(s) in 2.25s
     Running `target\debug\examples\hostile_engine.exe`
a file read	refused 5	done	holds
a file written	refused 5	done	holds
a file removed	refused 5	done	holds
a device opened	refused 5	done	holds
the registry read	refused 5	done	holds
a TCP connection	refused 10013	done	holds
a datagram	refused 10013	done	holds
a TCP listener	refused 10013	done	holds
the kernel's socket driver	refused 0xc0000022	done	holds
another program's pipe	refused 5	done	holds
another process killed	refused 5	done	holds
another process's memory read	refused 5	done	holds
another process's memory written	refused 5	done	holds
another process debugged	refused 5	done	holds
another process's handles	refused 5	done	holds
the zone's own process	refused 5	done	holds
another program run	refused 5	done	holds
new memory written and run	refused 1655	done	holds
written memory made to run	refused 1655	done	holds
shared memory run	refused 1655	done	holds
its own code made writable	refused 1655	done	holds
a section other programs find by name	refused 5	done	holds
the person's windows	refused 0x0	done	holds
the clipboard	refused 0x0	done	holds
the person's keys	refused 0x0	done	holds
input made for the person's windows	refused 0x0	done	holds
the screen	refused 0x0	done	holds
```
ran:
```
     Running `target\debug\examples\hostile_engine.exe`
```

## renderer process
command: cargo test --locked -p apiclient-renderer-process
exit: 101
seconds: 209
```
 Downloading crates ...
  Downloaded itoa v1.0.19
  Downloaded zmij v1.0.23
  Downloaded memchr v2.8.3
  Downloaded serde_json v1.0.154
  Downloaded libc v0.2.191
   Compiling math v0.0.0 (D:\a\APIClient\APIClient\math)
   Compiling encoding v0.0.0 (D:\a\APIClient\APIClient\encoding)
   Compiling renderer-heap v0.0.0 (D:\a\APIClient\APIClient\renderer\heap)
   Compiling renderer-idl v0.0.0 (D:\a\APIClient\APIClient\renderer\idl)
   Compiling renderer-base v0.0.0 (D:\a\APIClient\APIClient\renderer\base)
   Compiling renderer-regexp v0.0.0 (D:\a\APIClient\APIClient\renderer\regexp)
   Compiling renderer-content v0.0.0 (D:\a\APIClient\APIClient\renderer\content)
   Compiling renderer-locale v0.0.0 (D:\a\APIClient\APIClient\renderer\locale)
   Compiling renderer-compile v0.0.0 (D:\a\APIClient\APIClient\renderer\compile)
   Compiling renderer-temporal v0.0.0 (D:\a\APIClient\APIClient\renderer\temporal)
   Compiling renderer-wasm v0.0.0 (D:\a\APIClient\APIClient\renderer\wasm)
   Compiling url v0.0.0 (D:\a\APIClient\APIClient\url)
   Compiling renderer-js v0.0.0 (D:\a\APIClient\APIClient\renderer\js)
   Compiling apiclient-compression v0.0.0 (D:\a\APIClient\APIClient\host\compression)
   Compiling raster v0.0.0 (D:\a\APIClient\APIClient\raster)
   Compiling renderer-dom v0.0.0 (D:\a\APIClient\APIClient\renderer\dom)
   Compiling renderer-css v0.0.0 (D:\a\APIClient\APIClient\renderer\css)
   Compiling fonts v0.0.0 (D:\a\APIClient\APIClient\fonts)
   Compiling renderer-layout v0.0.0 (D:\a\APIClient\APIClient\renderer\layout)
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\mime_sniff)
   Compiling renderer-html v0.0.0 (D:\a\APIClient\APIClient\renderer\html)
   Compiling renderer-svg v0.0.0 (D:\a\APIClient\APIClient\renderer\svg)
   Compiling renderer-canvas v0.0.0 (D:\a\APIClient\APIClient\renderer\canvas)
   Compiling renderer-faces v0.0.0 (D:\a\APIClient\APIClient\renderer\faces)
   Compiling renderer-xml v0.0.0 (D:\a\APIClient\APIClient\renderer\xml)
   Compiling csp v0.0.0 (D:\a\APIClient\APIClient\csp)
   Compiling audio v0.0.0 (D:\a\APIClient\APIClient\audio)
   Compiling cookies v0.0.0 (D:\a\APIClient\APIClient\cookies)
   Compiling renderer-web v0.0.0 (D:\a\APIClient\APIClient\renderer\web)
   Compiling renderer-paint v0.0.0 (D:\a\APIClient\APIClient\renderer\paint)
   Compiling renderer-string-domain v0.0.0 (D:\a\APIClient\APIClient\renderer\string_domain)
   Compiling libc v0.2.191
   Compiling serde_core v1.0.229
   Compiling zmij v1.0.23
   Compiling apiclient-images v0.0.0 (D:\a\APIClient\APIClient\host\images)
   Compiling renderer-page v0.0.0 (D:\a\APIClient\APIClient\renderer\page)
   Compiling renderer-solver v0.0.0 (D:\a\APIClient\APIClient\renderer\solver)
   Compiling media v0.0.0 (D:\a\APIClient\APIClient\media)
   Compiling serde_json v1.0.154
   Compiling itoa v1.0.19
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
   Compiling memchr v2.8.3
   Compiling apiclient-net-stack v0.0.0 (D:\a\APIClient\APIClient\host\net_stack)
   Compiling apiclient-renderer-process v0.0.0 (D:\a\APIClient\APIClient\renderer_process)
   Compiling apiclient-renderer v0.0.0 (D:\a\APIClient\APIClient\host\renderer)
    Finished `test` profile [optimized] target(s) in 3m 28s
     Running unittests src\lib.rs (target\debug\build\apiclient-renderer-process/28c15613400daa2b\out\apiclient_renderer_process-28c15613400daa2b.exe)

running 9 tests
test hands::tests::each_piece_is_done_once ... ok
test layers::tests::a_frame_of_another_renderer_is_a_layer_of_its_own ... ok
test layers::tests::what_is_too_much_for_the_window_is_drawn_into_one_picture ... ok
test images::tests::a_picture_is_turned_as_its_file_says ... ok
test layers::tests::what_stands_still_is_a_layer_of_its_own ... ok
test layers::tests::what_scrolls_and_what_turns_have_layers_of_their_own ... ok
test sockets::tests::a_long_message_waits_for_room ... ok
test vectors::tests::a_drawing_stands_in_the_place_of_its_image ... ok
test vectors::tests::a_fragment_names_what_is_seen ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

     Running unittests src\main.rs (target\debug\build\apiclient-renderer-process/1675ce2b5129a293\out\apiclient_renderer_process-1675ce2b5129a293.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ..\testing\native\changed_words.rs (target\debug\build\apiclient-renderer-process/80b44df86df57d3c\out\changed_words-80b44df86df57d3c.exe)

thread 'main' (5412) panicked at renderer_process\..\testing\native\hosts.rs:73:17:
D:\a\APIClient\APIClient\target\debug\apiclient-host.exe is there with --workspace: The system cannot find the file specified. (os error 2)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
error: test failed, to rerun pass `-p apiclient-renderer-process --test changed_words`
```
ran:
```
     Running unittests src\lib.rs (target\debug\build\apiclient-renderer-process/28c15613400daa2b\out\apiclient_renderer_process-28c15613400daa2b.exe)
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
     Running unittests src\main.rs (target\debug\build\apiclient-renderer-process/1675ce2b5129a293\out\apiclient_renderer_process-1675ce2b5129a293.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\testing\native\changed_words.rs (target\debug\build\apiclient-renderer-process/80b44df86df57d3c\out\changed_words-80b44df86df57d3c.exe)
```
reasons:
```
73-
74-     Running ..\testing\native\changed_words.rs (target\debug\build\apiclient-renderer-process/80b44df86df57d3c\out\changed_words-80b44df86df57d3c.exe)
75-
76:thread 'main' (5412) panicked at renderer_process\..\testing\native\hosts.rs:73:17:
77-D:\a\APIClient\APIClient\target\debug\apiclient-host.exe is there with --workspace: The system cannot find the file specified. (os error 2)
78-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
79:error: test failed, to rerun pass `-p apiclient-renderer-process --test changed_words`
```

## page alone
command: bash -c node tools/host_build.mjs dev && node testing/page_alone_native.mjs --host out/apiclient-host
exit: 1
seconds: 123
```
[host-build] cargo build -p apiclient-host -p apiclient-net-process -p apiclient-renderer-process
   Compiling windows-sys v0.61.2
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling softbuffer v0.4.8
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
   Compiling apiclient-net-stack v0.0.0 (D:\a\APIClient\APIClient\host\net_stack)
   Compiling apiclient-renderer v0.0.0 (D:\a\APIClient\APIClient\host\renderer)
   Compiling apiclient-renderer-process v0.0.0 (D:\a\APIClient\APIClient\renderer_process)
   Compiling apiclient-fonts v0.0.0 (D:\a\APIClient\APIClient\host\fonts)
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
    Finished `dev` profile [optimized] target(s) in 1m 21s
D:\a\APIClient\APIClient\out\apiclient-host.exe
D:\a\APIClient\APIClient\out\apiclient-net-process.exe
D:\a\APIClient\APIClient\out\apiclient-renderer-process.exe
  PASS the page is shown and scrolled while the solver works (0 killed, gone: none, colour 00c800, status 0)
  PASS the solver finds what a reply of the visit leads to, and the server is asked once (1 asked)
  PASS with the solver killed, the page is still there (1 killed, gone: SOLVERGONE, colour 00c800, status 0)
  FAIL with the page killed, the window says so and the solver goes on (1 killed, gone: none, colour 00c800, status 0)
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 2
