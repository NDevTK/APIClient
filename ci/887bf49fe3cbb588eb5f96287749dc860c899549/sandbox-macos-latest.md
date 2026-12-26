# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: 887bf49fe3cbb588eb5f96287749dc860c899549
run: https://github.com/NDevTK/APIClient/actions/runs/51990623935 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 0
```
rustc 1.97.0 (2d8144b78 2026-07-07)
binary: rustc
commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3
commit-date: 2026-07-07
host: aarch64-apple-darwin
release: 1.97.0
LLVM version: 22.1.6
```

## clippy (probe)
command: cargo clippy --locked -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 9
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
    Checking apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
    Checking apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized + debuginfo] target(s) in 9.09s
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 14
```
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling libc v0.2.191
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized + debuginfo] target(s) in 4.58s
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
seconds: 44
```
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2725]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2725],"exit":"code","status":0}
ok    too-long: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-too-long-2700/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2724],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2726]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2726],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2727]}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2728]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2728],"exit":"code","status":0}
ok    another-form: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-form-2700/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2727],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2729]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2729],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2730]}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2731]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2731],"exit":"code","status":0}
ok    a-part: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-a-part-2700/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2730],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2732]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2732],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2733]}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2734]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2734],"exit":"code","status":0}
ok    another-file: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-file-2700/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2733],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2735]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2735],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2822]}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2825]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2825],"exit":"code","status":0}
ok    without-end: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-without-end-2700/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2822],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2829]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2831]}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2834]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2834],"exit":"code","status":0}
ok    ends: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-ends-2700/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2831],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2839]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2839],"exit":"code","status":101}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2842]}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2845]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2845],"exit":"code","status":0}
ok    killed: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-killed-2700/fonts/b.ttf: the font process ended (Code(101))
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2842],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2849]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2849],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2981]}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2983]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2983],"exit":"code","status":0}
ok    silent: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-silent-2700/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2981],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2700,"pids":[2986]}
@ENDED {"role":"fonts","zone_pid":2700,"pids":[2986],"exit":"code","status":0}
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
     Running unittests src/lib.rs (target/debug/deps/apiclient_fonts-d75b2b4fea317a99)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
     Running ../../testing/native/font_process.rs (target/debug/deps/font_process-58ee23c9767831a0)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 0
seconds: 15
```
   Compiling crypto v0.0.0 (/Users/runner/work/APIClient/APIClient/crypto)
    Finished `test` profile [optimized + debuginfo] target(s) in 13.09s
     Running unittests src/lib.rs (target/debug/deps/crypto-b75e1265e9e42856)

running 64 tests
test aes::aes_test::gcm_vectors ... ok
test aes::aes_test::modes_are_chained_as_defined ... ok
test aes::aes_test::test_vectors ... ok
test aes::aes_test::counters_wrap_at_their_width ... ok
test bn::bn_test::mod_mul_test_vectors ... ok
test bn::bn_test::product_test_vectors ... ok
test bn::bn_test::quotient_test_vectors ... ok
test bn::bn_test::shift_test_vectors ... ok
test bytestring::tests::add_asn1 ... ok
test bytestring::tests::add_asn1_uint64 ... ok
test bytestring::tests::add_oid_from_text ... ok
test bytestring::tests::asn1_oid_to_text ... ok
test bytestring::tests::asn1_relative_oid_to_text ... ok
test bytestring::tests::der ... ok
test bytestring::tests::flush_asn1_set_of ... ok
test bytestring::tests::get_asn1_uint64 ... ok
test bytestring::tests::get_optional_asn1_bool ... ok
test bytestring::tests::get_u64_decimal ... ok
test bytestring::tests::length_prefix_overflow_fails ... ok
test bytestring::tests::prefixes ... ok
test bytestring::tests::reads ... ok
test bytestring::tests::u48_and_u64 ... ok
test chacha::chacha_test::counter_overflow ... ok
test chacha::chacha_test::test_vector ... ok
test aes::aes_test::implementations_agree ... ok
test cipher::e_chacha20poly1305_test::test_vectors ... ok
test cipher::e_chacha20poly1305_test::lengths_are_sealed_as_defined ... ok
test curve25519::curve25519::tests::public_from_private_is_the_ladder_on_the_base_point ... ok
test curve25519::curve25519::tests::small_order ... ok
test curve25519::curve25519::tests::test_vector ... ok
test digest::tests::a_hash_goes_on_from_its_state ... ok
test digest::tests::sizes_and_abc ... ok
test digest::tests::the_portable_compressions_give_the_standard_s_digests ... ok
test curve25519::curve25519::tests::iterated ... ok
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
test sha::tests::digest_test_vectors ... ok
test sha::tests::hardware_paths_agree_with_nohw ... ok
test sha::tests::sha1_transform_is_one_compression ... ok
test sha::tests::split_updates_agree ... ok
test ecdsa::ecdsa_test::sign_vectors ... ok
test ec::ec_test::scalar_base_mult ... ok

test result: ok. 64 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.34s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/deps/crypto-b75e1265e9e42856)
test result: ok. 64 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.34s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 3
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized + debuginfo] target(s) in 1.54s
     Running `target/debug/examples/hostile_engine`
/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/hostile-engine-3498/victim: replacing existing signature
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
seconds: 168
```
   Compiling renderer-locale v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/locale)
   Compiling renderer-base v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/base)
   Compiling renderer-regexp v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/regexp)
   Compiling renderer-idl v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/idl)
   Compiling renderer-content v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/content)
   Compiling renderer-compile v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/compile)
   Compiling url v0.0.0 (/Users/runner/work/APIClient/APIClient/url)
   Compiling renderer-js v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/js)
   Compiling fonts v0.0.0 (/Users/runner/work/APIClient/APIClient/fonts)
   Compiling raster v0.0.0 (/Users/runner/work/APIClient/APIClient/raster)
   Compiling renderer-dom v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/dom)
   Compiling cookies v0.0.0 (/Users/runner/work/APIClient/APIClient/cookies)
   Compiling renderer-css v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/css)
   Compiling renderer-html v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/html)
   Compiling renderer-layout v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/layout)
   Compiling renderer-faces v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/faces)
   Compiling renderer-web v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/web)
   Compiling renderer-paint v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/paint)
   Compiling zmij v1.0.23
   Compiling serde_core v1.0.229
   Compiling renderer-string-domain v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/string_domain)
   Compiling renderer-page v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/page)
   Compiling serde_json v1.0.154
   Compiling apiclient-compression v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compression)
   Compiling apiclient-images v0.0.0 (/Users/runner/work/APIClient/APIClient/host/images)
   Compiling renderer-solver v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/solver)
   Compiling memchr v2.8.3
   Compiling itoa v1.0.19
   Compiling apiclient-renderer v0.0.0 (/Users/runner/work/APIClient/APIClient/host/renderer)
   Compiling apiclient-renderer-process v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 2m 34s
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-3c5b2ca3294425e3)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-86098b57f25004ce)
unbuilt expression: more steps, [], threw ["SyntaxError: unknown()", "SyntaxError: unknown() a", "SyntaxError: unknown() 0", "SyntaxError: unknown() aa", "SyntaxError: unknown() a0", "SyntaxError: unknown() aaa", "SyntaxError: unknown() aa0", "SyntaxError: unknown() a.", "SyntaxError: unknown() a(", "SyntaxError: unknown() aaaa", "SyntaxError: unknown() aaa0", "TypeError: Cannot read properties of undefined (reading 'apply')", "SyntaxError: unknown() aa.", "SyntaxError: unknown() aa("]
found  hash-decoded: List([Open { address: Str("http://page.test/hash-decoded.html?q=1#%3Cscript%3Ealert(1)%3C/script%3E"), name: None, referrer: None }])
found  helper-unchecked: List([Open { address: Str("http://page.test/helper-checked.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
found  helper-name: List([Open { address: Str("http://page.test/helper-sources.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
found  helper-hash: List([Open { address: Str("http://page.test/helper-sources.html?q=1#%3Cscript%3Ealert(2)%3C/script%3E"), name: None, referrer: None }])
unbuilt stored-item: more steps, [], threw []
found  name-attribute: List([Open { address: Str("http://page.test/name-attribute.html?q=1#a"), name: Some(Str("go:\"><script>alert(1)</script>")), referrer: None }])
found  name-write: List([Open { address: Str("http://page.test/name-write.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
unbuilt named-eval: [], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-timer: [], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-write: [], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-assign: [], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-called: [], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
found  query-decoded: List([Open { address: Str("http://page.test/query-decoded.html?q=%3Cscript%3Ealert(1)%3C/script%3E#a"), name: None, referrer: None }])
unbuilt relay: more steps, [], threw []
unbuilt cookie-same-host: more steps, ["Web IDL: an unknown without an example as a text"], threw ["URIError: URI malformed"]
unbuilt cookie-subdomain: more steps, ["Web IDL: an unknown without an example as a text"], threw ["URIError: URI malformed"]
17 visits solved, 7 of 17 stated findings found
breaks honest: heard
breaks long: Bytes(Long { is: 4294967295, most: 50189 })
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
flood gaps: ended behind 571139 messages
flood records: ended behind 852176 messages
renderer_process: every test passed
```
ran:
```
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-3c5b2ca3294425e3)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-86098b57f25004ce)
```

red steps: 0
