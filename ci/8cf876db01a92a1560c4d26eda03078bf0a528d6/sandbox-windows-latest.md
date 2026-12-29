# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 8cf876db01a92a1560c4d26eda03078bf0a528d6
run: https://github.com/NDevTK/APIClient/actions/runs/52442425161 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 0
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
seconds: 9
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
    Finished `dev` profile [optimized] target(s) in 7.19s
```

## windows
command: env cargo test --locked -p apiclient-window --test system
exit: 0
seconds: 14
```
 Downloading crates ...
  Downloaded bitflags v2.13.2
  Downloaded windows-targets v0.52.6
  Downloaded smol_str v0.2.2
  Downloaded cursor-icon v1.2.0
  Downloaded cfg_aliases v0.2.2
  Downloaded dpi v0.1.2
  Downloaded pin-project-lite v0.2.18
  Downloaded serde v1.0.229
  Downloaded raw-window-handle v0.6.2
  Downloaded tracing-core v0.1.36
  Downloaded serde_core v1.0.229
  Downloaded softbuffer v0.4.8
  Downloaded unicode-segmentation v1.13.3
  Downloaded tracing v0.1.44
  Downloaded winit v0.30.12
  Downloaded windows_x86_64_msvc v0.52.6
  Downloaded windows-sys v0.52.0
   Compiling windows_x86_64_msvc v0.52.6
   Compiling pin-project-lite v0.2.18
   Compiling tracing-core v0.1.36
   Compiling cfg_aliases v0.2.2
   Compiling winit v0.30.12
   Compiling windows-link v0.2.1
   Compiling raw-window-handle v0.6.2
   Compiling tracing v0.1.44
   Compiling windows-sys v0.61.2
   Compiling dpi v0.1.2
   Compiling smol_str v0.2.2
   Compiling cursor-icon v1.2.0
   Compiling unicode-segmentation v1.13.3
   Compiling bitflags v2.13.2
   Compiling softbuffer v0.4.8
   Compiling windows-targets v0.52.6
   Compiling windows-sys v0.52.0
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
    Finished `test` profile [optimized] target(s) in 10.16s
     Running tests\system.rs (target\debug\build\apiclient-window/81602bf43431251c\out\system-81602bf43431251c.exe)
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
     Running tests\system.rs (target\debug\build\apiclient-window/81602bf43431251c\out\system-81602bf43431251c.exe)
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 21
```
   Compiling windows-sys v0.61.2
   Compiling crypto v0.0.0 (D:\a\APIClient\APIClient\crypto)
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `dev` profile [optimized] target(s) in 9.32s
     Running `target\debug\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
pump: who is always due hears its peers	Some(Some(Peer(0, Bytes([104, 101, 108, 108, 111]))))	Some(Some(Due))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: the terminal that the host writes to is not read	Some(10)	Some(11)	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=10013", Some(Ended(Code(0))), "ok")	"ok"	holds
renderer role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("0|5", Code(0))	0	holds
lockdown token: a file Users may read	("5", Code(0))	"0"	holds
win32k lockdown: user32.dll does not load	("1114", Code(0))	("0", Code(0))	holds
alternate desktop	("sbox_alternate_desktop_0xC04|sbox_alternate_desktop_0xC04", Code(0))	"Default"	holds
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
seconds: 36
```
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[6260]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[6260],"exit":"code","status":0}
ok    garbage: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-garbage-9040\fonts\b.ttf: the font process said what is no message: Long { is: 4294967295, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":9040,"pids":[8484],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[6912]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[6912],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[6492]}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[6884]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[6884],"exit":"code","status":0}
ok    too-long: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-too-long-9040\fonts\b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":9040,"pids":[6492],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[4336]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[4336],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[5460]}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[3896]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[3896],"exit":"code","status":0}
ok    another-form: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-form-9040\fonts\b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":9040,"pids":[5460],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[4020]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[4020],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[6644]}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[5068]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[5068],"exit":"code","status":0}
ok    a-part: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-a-part-9040\fonts\b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":9040,"pids":[6644],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[6796]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[6796],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[6868]}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[9088]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[9088],"exit":"code","status":0}
ok    another-file: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-file-9040\fonts\b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":9040,"pids":[6868],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[7136]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[7136],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[5772]}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[8232]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[8232],"exit":"code","status":0}
ok    without-end: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-without-end-9040\fonts\b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":9040,"pids":[5772],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[1364]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[1364],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[3420]}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[7540]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[7540],"exit":"code","status":0}
ok    ends: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-ends-9040\fonts\b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":9040,"pids":[3420],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[1504]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[1504],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[7180]}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[5888]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[5888],"exit":"code","status":0}
ok    silent: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-silent-9040\fonts\b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":9040,"pids":[7180],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9040,"pids":[7220]}
@ENDED {"role":"fonts","zone_pid":9040,"pids":[7220],"exit":"code","status":0}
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
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
     Running ..\..\testing\native\font_process.rs (target\debug\build\apiclient-fonts/60e8089a04564f63\out\font_process-60e8089a04564f63.exe)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 0
seconds: 8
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

test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 0.81s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src\lib.rs (target\debug\build\crypto/ab2bf5b34e833109\out\crypto-ab2bf5b34e833109.exe)
test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 0.81s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 3
```
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `dev` profile [optimized] target(s) in 1.96s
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

## read-only memory
command: cargo run --locked -p apiclient-sandbox --example read_only_memory
exit: 1
seconds: 0
```
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `dev` profile [optimized] target(s) in 0.42s
     Running `target\debug\examples\read_only_memory.exe`
it is read as it was written	true
a write to what it reads	 Terminated(-1073741819)	alone: exit code: 0xc0000005	writable: done	holds
what it reads made writable	refused 87 Code(0)	alone: refused 87	writable: done	holds
a view of it for writing	refused 5 Code(0)	alone: refused 5	writable: done	holds
a handle of it that may write	refused 5 Code(0)	alone: refused 5	writable: done	holds
whoever may use it written anew	refused 5 Code(0)	alone: refused 5	writable: refused 1350	REFUSED

error: process didn't exit successfully: `target\debug\examples\read_only_memory.exe` (exit code: 1)
```
ran:
```
     Running `target\debug\examples\read_only_memory.exe`
```
reasons:
```
8-a handle of it that may write	refused 5 Code(0)	alone: refused 5	writable: done	holds
9-whoever may use it written anew	refused 5 Code(0)	alone: refused 5	writable: refused 1350	REFUSED
10-
11:error: process didn't exit successfully: `target\debug\examples\read_only_memory.exe` (exit code: 1)
```

