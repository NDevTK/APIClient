# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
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
host: x86_64-unknown-linux-gnu
release: 1.97.0
LLVM version: 22.1.6
```

## clippy (probe)
command: cargo clippy --locked -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 2
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
    Checking apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
    Checking apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized + debuginfo] target(s) in 2.09s
```

## apparmor profile
command: sudo bash host/sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/target/debug/** /home/runner/work/APIClient/APIClient/out/drivers/*
exit: 0
seconds: 0
```
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 12
```
   Compiling libc v0.2.191
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized + debuginfo] target(s) in 3.18s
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
seconds: 59
```
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9318,9319]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9318,9319],"exit":"code","status":0}
ok    too-long: /tmp/fonts-too-long-9290/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9316,9317],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9320,9321]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9320,9321],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9322,9323]}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9324,9325]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9324,9325],"exit":"code","status":0}
ok    another-form: /tmp/fonts-another-form-9290/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9322,9323],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9326,9327]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9326,9327],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9328,9329]}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9330,9331]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9330,9331],"exit":"code","status":0}
ok    a-part: /tmp/fonts-a-part-9290/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9328,9329],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9332,9333]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9332,9333],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9334,9335]}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9336,9337]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9336,9337],"exit":"code","status":0}
ok    another-file: /tmp/fonts-another-file-9290/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9334,9335],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9338,9339]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9338,9339],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9345,9346]}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9347,9348]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9347,9348],"exit":"code","status":0}
ok    without-end: /tmp/fonts-without-end-9290/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9345,9346],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9349,9350]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9349],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9351,9352]}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9353,9354]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9353,9354],"exit":"code","status":0}
ok    ends: /tmp/fonts-ends-9290/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9351,9352],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9355,9356]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9355],"exit":"terminated","status":9}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9357,9358]}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9359,9360]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9359,9360],"exit":"code","status":0}
ok    killed: /tmp/fonts-killed-9290/fonts/b.ttf: the font process ended (Terminated(9))
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9357,9358],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9361,9362]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9361,9362],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9364,9365]}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9366,9367]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9366,9367],"exit":"code","status":0}
ok    silent: /tmp/fonts-silent-9290/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9364,9365],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9290,"pids":[9368,9369]}
@ENDED {"role":"fonts","zone_pid":9290,"pids":[9368,9369],"exit":"code","status":0}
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
     Running unittests src/lib.rs (target/debug/deps/apiclient_fonts-506d60579f203036)
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 23.64s
     Running ../../testing/native/font_process.rs (target/debug/deps/font_process-64750887c021ea83)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 0
seconds: 8
```
   Compiling crypto v0.0.0 (/home/runner/work/APIClient/APIClient/crypto)
    Finished `test` profile [optimized + debuginfo] target(s) in 6.83s
     Running unittests src/lib.rs (target/debug/deps/crypto-7882ca5dbe2ccd15)

running 64 tests
test aes::aes_test::gcm_vectors ... ok
test aes::aes_test::modes_are_chained_as_defined ... ok
test aes::aes_test::test_vectors ... ok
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
test aes::aes_test::counters_wrap_at_their_width ... ok
test bytestring::tests::prefixes ... ok
test bytestring::tests::reads ... ok
test bytestring::tests::u48_and_u64 ... ok
test chacha::chacha_test::counter_overflow ... ok
test bytestring::tests::length_prefix_overflow_fails ... ok
test chacha::chacha_test::test_vector ... ok
test cipher::e_chacha20poly1305_test::test_vectors ... ok
test cipher::e_chacha20poly1305_test::lengths_are_sealed_as_defined ... ok
test aes::aes_test::implementations_agree ... ok
test curve25519::curve25519::tests::small_order ... ok
test curve25519::curve25519::tests::test_vector ... ok
test digest::tests::a_hash_goes_on_from_its_state ... ok
test digest::tests::sizes_and_abc ... ok
test curve25519::curve25519::tests::public_from_private_is_the_ladder_on_the_base_point ... ok
test digest::tests::the_portable_compressions_give_the_standard_s_digests ... ok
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
test ecdsa::ecdsa_test::verify_vectors ... ok
test sha::tests::hardware_paths_agree_with_nohw ... ok
test sha::tests::sha1_transform_is_one_compression ... ok
test sha::tests::digest_test_vectors ... ok
test sha::tests::split_updates_agree ... ok
test ecdsa::ecdsa_test::sign_vectors ... ok
test ec::ec_test::scalar_base_mult ... ok

test result: ok. 64 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.03s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/deps/crypto-7882ca5dbe2ccd15)
test result: ok. 64 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.03s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 4
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized + debuginfo] target(s) in 0.81s
     Running `target/debug/examples/hostile_engine`
a file read	refused 1	done	holds
a file written	refused 1	done	holds
a file removed	Terminated(31)	done	holds
a device opened	refused 1	done	holds
another process's memory by its file	refused 1	done	holds
a TCP connection	Terminated(31)	done	holds
a datagram	Terminated(31)	done	holds
a TCP listener	Terminated(31)	done	holds
the kernel's routing socket	Terminated(31)	done	holds
a local socket, as the window system's is	Terminated(31)	done	holds
another process killed	Terminated(31)	done	holds
another process aborted, by the one signal the list allows	refused 3	done	holds
another process traced	Terminated(31)	done	holds
another process's memory read	Terminated(31)	done	holds
another process's memory written	Terminated(31)	done	holds
another process's descriptor taken	Terminated(31)	done	holds
another program run	Terminated(31)	done	holds
a second process	Terminated(31)	done	holds
new memory written and run	Terminated(31)	done	holds
written memory made to run	Terminated(31)	done	holds
written memory made to run, with a protection key	Terminated(31)	done	holds
a file of its own in memory run	Terminated(31)	done	holds
shared memory run	Terminated(31)	done	holds
readable memory that runs	Terminated(31)	done	holds
a user namespace of its own	Terminated(31)	done	holds
an io_uring	Terminated(31)	done	holds
a userfaultfd	Terminated(31)	done	holds
a key kept in the kernel	Terminated(31)	done	holds
more memory than its limit	refused 12	done	holds
a descriptor besides its channel and /dev/null	refused: none is open	done	holds
every system call the list leaves out	999 of 999 ended it []	done	holds
the listed calls with what they are refused	50 of 50 ended it []	done	holds
numbers past the sweep, which the filter's one last rule ends, and the x32 table's	59 of 59 ended it []	done	holds
the 32-bit table	1 of 1 ended it []	done	holds
memory merged with other processes'	("refused 1", Code(0))	the advice the engine's own allocator gives	holds
the two calls the kernel lets past every filter	[("", Terminated(4)), ("refused 71", Code(0))] on Linux 7.0.0-1024-azure	none: only a probe's trampoline makes them	holds
```
ran:
```
     Running `target/debug/examples/hostile_engine`
```

## renderer process
command: cargo test --locked -p apiclient-renderer-process
exit: 0
seconds: 100
```
   Compiling renderer-locale v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/locale)
   Compiling renderer-idl v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/idl)
   Compiling renderer-base v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/base)
   Compiling renderer-regexp v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/regexp)
   Compiling url v0.0.0 (/home/runner/work/APIClient/APIClient/url)
   Compiling renderer-content v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/content)
   Compiling renderer-compile v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/compile)
   Compiling fonts v0.0.0 (/home/runner/work/APIClient/APIClient/fonts)
   Compiling renderer-js v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/js)
   Compiling raster v0.0.0 (/home/runner/work/APIClient/APIClient/raster)
   Compiling cookies v0.0.0 (/home/runner/work/APIClient/APIClient/cookies)
   Compiling zmij v1.0.23
   Compiling serde_core v1.0.229
   Compiling renderer-string-domain v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/string_domain)
   Compiling renderer-dom v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/dom)
   Compiling renderer-css v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/css)
   Compiling renderer-html v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/html)
   Compiling serde_json v1.0.154
   Compiling apiclient-compression v0.0.0 (/home/runner/work/APIClient/APIClient/host/compression)
   Compiling renderer-layout v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/layout)
   Compiling apiclient-images v0.0.0 (/home/runner/work/APIClient/APIClient/host/images)
   Compiling renderer-faces v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/faces)
   Compiling renderer-paint v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/paint)
   Compiling renderer-web v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/web)
   Compiling itoa v1.0.19
   Compiling memchr v2.8.3
   Compiling apiclient-renderer v0.0.0 (/home/runner/work/APIClient/APIClient/host/renderer)
   Compiling renderer-page v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/page)
   Compiling renderer-solver v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/solver)
   Compiling apiclient-renderer-process v0.0.0 (/home/runner/work/APIClient/APIClient/renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 1m 28s
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-d2546c3b3eed52c9)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-05464a697d0652df)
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
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-d2546c3b3eed52c9)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-05464a697d0652df)
```

red steps: 0
