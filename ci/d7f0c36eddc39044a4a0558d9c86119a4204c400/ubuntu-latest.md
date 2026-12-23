# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: d7f0c36eddc39044a4a0558d9c86119a4204c400
run: https://github.com/NDevTK/APIClient/actions/runs/51198493612 attempt 1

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

## fmt
command: cargo fmt --check
exit: 0
seconds: 2
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --all-targets -- -D warnings
exit: 0
seconds: 116
```
    Checking p384 v0.14.0
    Checking rustc-hash v2.1.3
    Checking arbitrary v1.5.0
    Checking base64 v0.22.1
   Compiling zerocopy v0.8.66
    Checking cranelift-control v0.138.0
    Checking regalloc2 v0.15.3
   Compiling wasmtime v51.0.0
    Checking semver v1.0.28
    Checking wasmparser v0.263.0
   Compiling async-trait v0.1.92
   Compiling x11-dl v2.21.0
   Compiling tiny-xlib v0.2.5
   Compiling ahash v0.8.15
    Checking leb128fmt v0.1.0
   Compiling smithay-client-toolkit v0.19.2
   Compiling mime_sniff v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/mime_sniff)
    Checking termcolor v1.4.1
   Compiling apiclient-view v0.0.0 (/home/runner/work/APIClient/APIClient/host/view)
    Checking wasmprinter v0.263.0
    Checking wasm-encoder v0.263.0
    Checking object v0.40.0
    Checking wasmtime-internal-component-util v51.0.0
   Compiling cfg_aliases v0.2.2
    Checking either v1.19.0
   Compiling apiclient-engine v0.0.0 (/home/runner/work/APIClient/APIClient/host/engine)
   Compiling winit v0.30.12
    Checking wasmtime-environ v51.0.0
    Checking percent-encoding v2.3.2
    Checking linux-raw-sys v0.4.15
    Checking itertools v0.14.0
    Checking wayland-protocols v0.32.13
    Checking polling v3.11.0
   Compiling apiclient-zone v0.0.0 (/home/runner/work/APIClient/APIClient/host/zone)
    Checking pin-project-lite v0.2.18
    Checking tracing-core v0.1.36
    Checking as-raw-xcb-connection v1.0.1
   Compiling ref-cast v1.0.27
    Checking itoa v1.0.19
    Checking slab v0.4.12
    Checking calloop v0.13.0
    Checking tracing v0.1.44
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking memfd v0.6.6
    Checking gethostname v1.1.0
    Checking memmap2 v0.9.12
   Compiling ref-cast-impl v1.0.27
   Compiling apiclient-compositor v0.0.0 (/home/runner/work/APIClient/APIClient/host/compositor)
    Checking cursor-icon v1.2.0
   Compiling fetch_metadata v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling apiclient-window v0.0.0 (/home/runner/work/APIClient/APIClient/host/window)
   Compiling http_cache v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/http_cache)
    Checking x11rb-protocol v0.13.2
    Checking xcursor v0.3.11
   Compiling cookie_jar v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/cookie_jar)
    Checking xkeysym v0.2.1
    Checking wayland-cursor v0.31.14
    Checking x11rb v0.13.2
    Checking wayland-csd-frame v0.3.0
    Checking calloop-wayland-source v0.3.0
    Checking wayland-protocols-wlr v0.3.12
    Checking bytemuck v1.25.2
   Compiling apiclient-net-process v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_process)
    Checking raw-window-handle v0.6.2
    Checking ctor v0.10.1
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Checking xkbcommon-dl v0.4.2
    Checking wayland-protocols-plasma v0.3.12
    Checking form_urlencoded v1.2.3
    Checking fastrand v2.5.0
    Checking smol_str v0.2.2
    Checking dpi v0.1.2
    Checking softbuffer v0.4.8
    Checking url v2.5.8
   Compiling apiclient-host v0.0.0 (/home/runner/work/APIClient/APIClient/host)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1m 55s
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 0
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.44s
```

## apparmor profile
command: sudo bash sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/host/target/host-dev/** /home/runner/work/APIClient/APIClient/engine/host/out/native-drivers/*
exit: 0
seconds: 0
```
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 0
seconds: 489
```

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_net

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_net_stack

running 1 test
test net_stack/src/quiche/http2/decoder/decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBufferSubset (line 148) ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 2 tests
test net_stack/src/quiche/http2/decoder/decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBuffer<'a>::advance_cursor (line 61) - compile fail ... ok
test net_stack/src/quiche/http2/decoder/decode_buffer.rs - quiche::http2::decoder::decode_buffer::DecodeBufferSubset<'a,'b>::new (line 167) - compile fail ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

all doctests ran in 0.19s; merged doctests compilation took 0.16s
   Doc-tests apiclient_sandbox

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_view

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_window

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_zone

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests cookie_jar

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests fetch_metadata

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests http_cache

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests mime_sniff

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests public_suffix

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_check-e725440324991979)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_compositor-dbbd13c7edecf1a2)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_engine-4762d958e27e7d62)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
     Running unittests src/bin/compile-engine.rs (target/host-dev/deps/compile_engine-d3a27c676db168d8)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-4f322e0ffa9dbf86)
engine_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_host-214e783021540955)
test result: ok. 155 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
     Running tests/engine_role.rs (target/host-dev/deps/engine_role-900c33afbc94407a)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net-101575a1abf471e8)
test result: ok. 38 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/net_process_ends.rs (target/host-dev/deps/net_process_ends-76983846fbf2a84b)
net_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_net_process-adda93c3d499cfd4)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/net_process_connect_errors.rs (target/host-dev/deps/net_process_connect_errors-37b7ff87bb88c135)
net_process_connect_errors: every row holds
     Running ../../testing/native/net_process_dns.rs (target/host-dev/deps/net_process_dns-450f733f56fdd767)
     Running ../../testing/native/net_process_proxy_auth.rs (target/host-dev/deps/net_process_proxy_auth-0d6b8b32166085e5)
net_process_proxy_auth: every row holds
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net_stack-be8161097490f07c)
test result: ok. 3505 passed; 0 failed; 26 ignored; 0 measured; 0 filtered out; finished in 2.09s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_sandbox-6473c6dd9b1f81d7)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.81s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_view-9628deacce6b9e36)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_window-7b272b53ec933fce)
test result: ok. 5 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_zone-02b3efd7ba1e8f91)
test result: ok. 76 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
     Running unittests src/lib.rs (target/host-dev/deps/cookie_jar-2f1958f872e76129)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/fetch_metadata-115915bcdff6b8e5)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/http_cache-91b0d1c2092a25d9)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/mime_sniff-75f73f229b563525)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/public_suffix-c251efdd9ac0a5e9)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 10
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.50s
     Running `target/host-dev/examples/sandbox_probe`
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
engine role sealed: exec	Terminated(31)	Code(0)	holds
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
     Running `target/host-dev/examples/sandbox_probe`
```

## wire
command: bash -c chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
  && node ../testing/wire_native.mjs --chrome "$chrome" - /home/runner/work/_temp/cft
exit: 0
seconds: 59
```
   Compiling syn v3.0.10
   Compiling der v0.8.3
   Compiling crypto-common v0.2.2
   Compiling block-buffer v0.12.1
   Compiling crypto-bigint v0.7.11
   Compiling digest v0.11.3
   Compiling inout v0.2.6
   Compiling hmac v0.13.0
   Compiling cfg-if v1.0.5
   Compiling base16ct v1.0.0
   Compiling synstructure v0.14.0
   Compiling sec1 v0.8.1
   Compiling hkdf v0.13.0
   Compiling writeable v0.6.4
   Compiling litemap v0.8.3
   Compiling utf_types v1.0.0
   Compiling cipher v0.5.2
   Compiling zerofrom-derive v0.1.8
   Compiling yoke-derive v0.8.4
   Compiling zerovec-derive v0.11.7
   Compiling zerofrom v0.1.8
   Compiling displaydoc v0.2.7
   Compiling yoke v0.8.4
   Compiling primefield v0.14.0
   Compiling elliptic-curve v0.14.3
   Compiling zerovec v0.11.9
   Compiling zerotrie v0.2.5
   Compiling utf8_iter v1.1.0
   Compiling universal-hash v0.6.1
   Compiling icu_normalizer_data v2.3.0
   Compiling icu_properties_data v2.3.0
   Compiling wnaf v0.14.1
   Compiling rfc6979 v0.6.0
   Compiling tinystr v0.8.5
   Compiling potential_utf v0.1.6
   Compiling signature v3.0.0
   Compiling icu_collections v2.3.0
   Compiling icu_locale_core v2.4.0
   Compiling libc v0.2.191
   Compiling ecdsa v0.17.0
   Compiling primeorder v0.14.0
   Compiling sha2 v0.11.3
   Compiling smallvec v1.16.6
   Compiling polyval v0.7.3
   Compiling icu_provider v2.4.0
   Compiling icu_normalizer v2.3.0
   Compiling icu_properties v2.3.0
   Compiling aead v0.6.1
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling public_suffix v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling getrandom v0.4.3
   Compiling ghash v0.6.0
   Compiling poly1305 v0.9.1
   Compiling idna_adapter v1.2.2
   Compiling chacha20 v0.10.2
   Compiling ctr v0.10.1
   Compiling aes v0.9.4
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-net-stack v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_stack)
   Compiling chacha20poly1305 v0.11.0
   Compiling idna v1.1.0
   Compiling aes-gcm v0.11.1
   Compiling p521 v0.14.0
   Compiling p384 v0.14.0
   Compiling p256 v0.14.0
   Compiling apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
   Compiling base64 v0.22.1
   Compiling apiclient-net-process v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_process)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 41.57s
[native-host] cargo build --locked --profile host-dev -p apiclient-net --example net_send_replay (target /home/runner/work/APIClient/APIClient/engine/.work/cargo-host-a90721a3b031e0e1c8bfc34ece79b660, locked with its copies)
   Compiling apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.35s
sandbox control	exec Terminated(31)	idle Code(0)
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
Chrome's first request came 1607 ms after its launch
@PROCESS {"role":"network","zone_pid":19697,"pids":[19699,19700]}
reply	200	h2	2
reply	200	h2	2
connections: A 4 (3 without a request) B 1 (0 without a request); requests: A 2 B 2
0 differences: 0 caused by a managed Chrome policy, 0 not
```

red steps: 0
