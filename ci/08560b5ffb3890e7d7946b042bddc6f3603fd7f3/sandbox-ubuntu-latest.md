# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 08560b5ffb3890e7d7946b042bddc6f3603fd7f3
run: https://github.com/NDevTK/APIClient/actions/runs/52250283349 attempt 1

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
exit: 0
seconds: 2
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
    Checking apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
    Checking apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 1.53s
```

## apparmor profile
command: sudo bash host/sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/target/debug/** /home/runner/work/APIClient/APIClient/out/**
exit: 0
seconds: 0
```
```

## windows
command: xvfb-run -a -s -screen 0 1280x800x24 cargo test --locked -p apiclient-window --test system
exit: 101
seconds: 35
```
  Downloaded x11rb-protocol v0.13.2
  Downloaded winit v0.30.12
  Downloaded linux-raw-sys v0.4.15
  Downloaded linux-raw-sys v0.12.1
   Compiling cfg-if v1.0.5
   Compiling pkg-config v0.3.34
   Compiling bitflags v2.13.2
   Compiling proc-macro2 v1.0.107
   Compiling rustix v1.1.6
   Compiling libloading v0.8.9
   Compiling once_cell v1.21.4
   Compiling linux-raw-sys v0.12.1
   Compiling quote v1.0.47
   Compiling unicode-ident v1.0.27
   Compiling log v0.4.35
   Compiling shlex v2.0.1
   Compiling find-msvc-tools v0.1.16
   Compiling wayland-sys v0.31.11
   Compiling cc v1.12.0
   Compiling dlib v0.5.3
   Compiling downcast-rs v1.2.1
   Compiling scoped-tls v1.0.1
   Compiling memchr v2.8.3
   Compiling smallvec v1.16.6
   Compiling wayland-client v0.31.15
   Compiling quick-xml v0.41.0
   Compiling libc v0.2.191
   Compiling wayland-backend v0.3.17
   Compiling syn v2.0.119
   Compiling wayland-scanner v0.31.11
   Compiling rustix v0.38.44
   Compiling thiserror v1.0.69
   Compiling linux-raw-sys v0.4.15
   Compiling version_check v0.9.5
   Compiling slab v0.4.12
   Compiling getrandom v0.4.3
   Compiling pin-project-lite v0.2.18
   Compiling zerocopy v0.8.66
   Compiling thiserror-impl v1.0.69
   Compiling as-raw-xcb-connection v1.0.1
   Compiling tracing-core v0.1.36
   Compiling tracing v0.1.44
   Compiling ahash v0.8.15
   Compiling memmap2 v0.9.12
   Compiling tiny-xlib v0.2.5
   Compiling polling v3.11.0
   Compiling gethostname v1.1.0
   Compiling x11-dl v2.21.0
   Compiling smithay-client-toolkit v0.19.2
   Compiling xkeysym v0.2.1
   Compiling calloop v0.13.0
   Compiling wayland-protocols v0.32.13
   Compiling cfg_aliases v0.2.2
   Compiling cursor-icon v1.2.0
   Compiling x11rb-protocol v0.13.2
   Compiling xcursor v0.3.11
   Compiling wayland-cursor v0.31.14
   Compiling wayland-csd-frame v0.3.0
   Compiling winit v0.30.12
   Compiling calloop-wayland-source v0.3.0
   Compiling raw-window-handle v0.6.2
   Compiling bytemuck v1.25.2
   Compiling ctor v0.10.1
   Compiling wayland-protocols-wlr v0.3.12
   Compiling x11rb v0.13.2
   Compiling wayland-protocols-plasma v0.3.12
   Compiling xkbcommon-dl v0.4.2
   Compiling dpi v0.1.2
   Compiling percent-encoding v2.3.2
   Compiling smol_str v0.2.2
   Compiling fastrand v2.5.0
   Compiling softbuffer v0.4.8
   Compiling apiclient-window v0.0.0 (/home/runner/work/APIClient/APIClient/host/window)
    Finished `test` profile [optimized] target(s) in 33.96s
     Running tests/system.rs (target/debug/build/apiclient-window/736e8e9bfca0a464/out/system-736e8e9bfca0a464)

thread 'main' (3735) panicked at /home/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/xkbcommon-dl-0.4.2/src/x11.rs:59:28:
Library libxkbcommon-x11.so could not be loaded.
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
error: test failed, to rerun pass `-p apiclient-window --test system`
```
ran:
```
     Running tests/system.rs (target/debug/build/apiclient-window/736e8e9bfca0a464/out/system-736e8e9bfca0a464)
```
reasons:
```
143-    Finished `test` profile [optimized] target(s) in 33.96s
144-     Running tests/system.rs (target/debug/build/apiclient-window/736e8e9bfca0a464/out/system-736e8e9bfca0a464)
145-
146:thread 'main' (3735) panicked at /home/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/xkbcommon-dl-0.4.2/src/x11.rs:59:28:
147-Library libxkbcommon-x11.so could not be loaded.
148-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
149:error: test failed, to rerun pass `-p apiclient-window --test system`
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 9
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
    Finished `dev` profile [optimized] target(s) in 1.42s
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
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9572,9573]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9572,9573],"exit":"code","status":0}
ok    too-long: /tmp/fonts-too-long-9544/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9570,9571],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9574,9575]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9574,9575],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9576,9577]}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9578,9579]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9578,9579],"exit":"code","status":0}
ok    another-form: /tmp/fonts-another-form-9544/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9576,9577],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9580,9581]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9580],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9582,9583]}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9584,9585]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9584,9585],"exit":"code","status":0}
ok    a-part: /tmp/fonts-a-part-9544/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9582,9583],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9586,9587]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9586,9587],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9588,9589]}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9590,9591]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9590,9591],"exit":"code","status":0}
ok    another-file: /tmp/fonts-another-file-9544/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9588,9589],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9592,9593]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9592,9593],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9595,9596]}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9597,9598]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9597,9598],"exit":"code","status":0}
ok    without-end: /tmp/fonts-without-end-9544/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9595,9596],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9599,9600]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9599],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9601,9602]}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9603,9604]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9603,9604],"exit":"code","status":0}
ok    ends: /tmp/fonts-ends-9544/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9601,9602],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9605,9606]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9605,9606],"exit":"terminated","status":9}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9607,9608]}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9609,9610]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9609,9610],"exit":"code","status":0}
ok    killed: /tmp/fonts-killed-9544/fonts/b.ttf: the font process ended (Terminated(9))
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9607,9608],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9611,9612]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9611,9612],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9616,9617]}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9618,9619]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9618,9619],"exit":"code","status":0}
ok    silent: /tmp/fonts-silent-9544/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9616,9617],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9544,"pids":[9620,9621]}
@ENDED {"role":"fonts","zone_pid":9544,"pids":[9620,9621],"exit":"code","status":0}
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
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 24.15s
     Running ../../testing/native/font_process.rs (target/debug/build/apiclient-fonts/98484e9940c4a02c/out/font_process-98484e9940c4a02c)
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
test sha::tests::digest_test_vectors ... ok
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

test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 0.97s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/build/crypto/3ae43a0ebacbf5eb/out/crypto-3ae43a0ebacbf5eb)
test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 0.97s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 4
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 0.45s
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
every system call the list leaves out	998 of 998 ended it []	done	holds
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
exit: 101
seconds: 119
```
 Downloading crates ...
  Downloaded itoa v1.0.19
  Downloaded zmij v1.0.23
  Downloaded serde_json v1.0.154
   Compiling math v0.0.0 (/home/runner/work/APIClient/APIClient/math)
   Compiling encoding v0.0.0 (/home/runner/work/APIClient/APIClient/encoding)
   Compiling renderer-heap v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/heap)
   Compiling renderer-idl v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/idl)
   Compiling renderer-base v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/base)
   Compiling renderer-locale v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/locale)
   Compiling renderer-regexp v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/regexp)
   Compiling renderer-wasm v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/wasm)
   Compiling renderer-content v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/content)
   Compiling renderer-compile v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/compile)
   Compiling renderer-temporal v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/temporal)
   Compiling renderer-js v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/js)
   Compiling url v0.0.0 (/home/runner/work/APIClient/APIClient/url)
   Compiling apiclient-compression v0.0.0 (/home/runner/work/APIClient/APIClient/host/compression)
   Compiling fonts v0.0.0 (/home/runner/work/APIClient/APIClient/fonts)
   Compiling raster v0.0.0 (/home/runner/work/APIClient/APIClient/raster)
   Compiling mime_sniff v0.0.0 (/home/runner/work/APIClient/APIClient/mime_sniff)
   Compiling renderer-dom v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/dom)
   Compiling renderer-css v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/css)
   Compiling renderer-html v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/html)
   Compiling renderer-layout v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/layout)
   Compiling renderer-canvas v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/canvas)
   Compiling renderer-xml v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/xml)
   Compiling renderer-svg v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/svg)
   Compiling renderer-faces v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/faces)
   Compiling csp v0.0.0 (/home/runner/work/APIClient/APIClient/csp)
   Compiling audio v0.0.0 (/home/runner/work/APIClient/APIClient/audio)
   Compiling cookies v0.0.0 (/home/runner/work/APIClient/APIClient/cookies)
   Compiling renderer-web v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/web)
   Compiling renderer-paint v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/paint)
   Compiling renderer-string-domain v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/string_domain)
   Compiling zmij v1.0.23
   Compiling serde_core v1.0.229
   Compiling apiclient-images v0.0.0 (/home/runner/work/APIClient/APIClient/host/images)
   Compiling serde_json v1.0.154
   Compiling media v0.0.0 (/home/runner/work/APIClient/APIClient/media)
   Compiling renderer-page v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/page)
   Compiling public_suffix v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling renderer-solver v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/solver)
   Compiling itoa v1.0.19
   Compiling memchr v2.8.3
   Compiling apiclient-net-stack v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_stack)
   Compiling apiclient-renderer-process v0.0.0 (/home/runner/work/APIClient/APIClient/renderer_process)
   Compiling apiclient-renderer v0.0.0 (/home/runner/work/APIClient/APIClient/host/renderer)
    Finished `test` profile [optimized] target(s) in 1m 59s
     Running unittests src/lib.rs (target/debug/build/apiclient-renderer-process/a3c990c9c76f0614/out/apiclient_renderer_process-a3c990c9c76f0614)

running 9 tests
test layers::tests::a_frame_of_another_renderer_is_a_layer_of_its_own ... ok
test layers::tests::what_is_too_much_for_the_window_is_drawn_into_one_picture ... ok
test images::tests::a_picture_is_turned_as_its_file_says ... ok
test hands::tests::each_piece_is_done_once ... ok
test layers::tests::what_scrolls_and_what_turns_have_layers_of_their_own ... ok
test layers::tests::what_stands_still_is_a_layer_of_its_own ... ok
test sockets::tests::a_long_message_waits_for_room ... ok
test vectors::tests::a_drawing_stands_in_the_place_of_its_image ... ok
test vectors::tests::a_fragment_names_what_is_seen ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

     Running unittests src/main.rs (target/debug/build/apiclient-renderer-process/da50e264a85c1efd/out/apiclient_renderer_process-da50e264a85c1efd)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/changed_words.rs (target/debug/build/apiclient-renderer-process/dd8ea2a4553d2e76/out/changed_words-dd8ea2a4553d2e76)

thread 'main' (13669) panicked at renderer_process/../testing/native/hosts.rs:73:17:
/home/runner/work/APIClient/APIClient/target/debug/apiclient-host is there with --workspace: No such file or directory (os error 2)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
error: test failed, to rerun pass `-p apiclient-renderer-process --test changed_words`
```
ran:
```
     Running unittests src/lib.rs (target/debug/build/apiclient-renderer-process/a3c990c9c76f0614/out/apiclient_renderer_process-a3c990c9c76f0614)
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
     Running unittests src/main.rs (target/debug/build/apiclient-renderer-process/da50e264a85c1efd/out/apiclient_renderer_process-da50e264a85c1efd)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/changed_words.rs (target/debug/build/apiclient-renderer-process/dd8ea2a4553d2e76/out/changed_words-dd8ea2a4553d2e76)
```
reasons:
```
70-
71-     Running ../testing/native/changed_words.rs (target/debug/build/apiclient-renderer-process/dd8ea2a4553d2e76/out/changed_words-dd8ea2a4553d2e76)
72-
73:thread 'main' (13669) panicked at renderer_process/../testing/native/hosts.rs:73:17:
74-/home/runner/work/APIClient/APIClient/target/debug/apiclient-host is there with --workspace: No such file or directory (os error 2)
75-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
76:error: test failed, to rerun pass `-p apiclient-renderer-process --test changed_words`
```

## page alone
command: bash -c node tools/host_build.mjs dev && node testing/page_alone_native.mjs --host out/apiclient-host
exit: 0
seconds: 68
```
[host-build] cargo build -p apiclient-host -p apiclient-net-process -p apiclient-renderer-process
   Compiling x11rb-protocol v0.13.2
   Compiling apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
   Compiling apiclient-host v0.0.0 (/home/runner/work/APIClient/APIClient/host)
   Compiling fetch_metadata v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling apiclient-view v0.0.0 (/home/runner/work/APIClient/APIClient/host/view)
   Compiling cookie_jar v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling apiclient-zone v0.0.0 (/home/runner/work/APIClient/APIClient/host/zone)
   Compiling http_cache v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling apiclient-renderer-process v0.0.0 (/home/runner/work/APIClient/APIClient/renderer_process)
   Compiling apiclient-net-process v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_process)
   Compiling x11rb v0.13.2
   Compiling winit v0.30.12
   Compiling softbuffer v0.4.8
   Compiling apiclient-window v0.0.0 (/home/runner/work/APIClient/APIClient/host/window)
    Finished `dev` profile [optimized] target(s) in 39.36s
/home/runner/work/APIClient/APIClient/out/apiclient-host
/home/runner/work/APIClient/APIClient/out/apiclient-net-process
/home/runner/work/APIClient/APIClient/out/apiclient-renderer-process
  PASS the page is shown and scrolled while the solver works (0 killed, gone: none, colour 00c800, status 0)
  PASS the solver finds what a reply of the visit leads to, and the server is asked once (1 asked)
  PASS with the solver killed, the page is still there (1 killed, gone: SOLVERGONE, colour 00c800, status 0)
  PASS with the page killed, the window says so and the solver goes on (1 killed, gone: PAGEGONE, colour ffffff, status 0)
```

red steps: 2
