# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: c9290ae8e59ffd77dd4401384f28d8625b6b783c
run: https://github.com/NDevTK/APIClient/actions/runs/50914926945 attempt 1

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

## fmt
command: cargo fmt --check
exit: 0
seconds: 3
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --all-targets -- -D warnings
exit: 0
seconds: 232
```
    Checking bumpalo v3.20.4
    Checking gimli v0.33.0
    Checking cranelift-bforest v0.138.0
    Checking postcard v1.2.0
   Compiling foreign-types-macros v0.2.4
   Compiling shlex v2.0.1
   Compiling rustix v1.1.6
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking arbitrary v1.5.0
   Compiling find-msvc-tools v0.1.16
    Checking rustc-hash v2.1.3
   Compiling cc v1.12.0
    Checking regalloc2 v0.15.3
    Checking cranelift-control v0.138.0
    Checking semver v1.0.28
   Compiling apiclient-view v0.0.0 (/Users/runner/work/APIClient/APIClient/host/view)
   Compiling mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
    Checking wasmparser v0.263.0
   Compiling wasmtime v51.0.0
    Checking termcolor v1.4.1
   Compiling cfg_aliases v0.2.2
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
   Compiling winit v0.30.12
    Checking wasmprinter v0.263.0
    Checking object v0.40.0
   Compiling async-trait v0.1.92
    Checking either v1.19.0
    Checking wasmtime-internal-component-util v51.0.0
    Checking wasmtime-environ v51.0.0
    Checking objc2-core-foundation v0.3.2
    Checking objc2 v0.5.3
    Checking itoa v1.0.19
   Compiling ref-cast v1.0.27
    Checking mach2 v0.6.0
    Checking core-foundation-sys v0.8.7
   Compiling apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
    Checking core-foundation v0.9.4
    Checking cranelift-frontend v0.138.0
    Checking cranelift-native v0.138.0
    Checking block2 v0.5.1
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
    Checking errno v0.3.15
    Checking bitflags v1.3.2
    Checking dispatch v0.2.0
   Compiling cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling apiclient-compositor v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compositor)
   Compiling fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
    Checking tracing-core v0.1.36
   Compiling apiclient-window v0.0.0 (/Users/runner/work/APIClient/APIClient/host/window)
    Checking foreign-types-shared v0.3.1
   Compiling http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
    Checking pin-project-lite v0.2.18
    Checking tracing v0.1.44
    Checking foreign-types v0.5.0
    Checking objc2-foundation v0.2.2
    Checking core-graphics-types v0.1.3
    Checking rayon v1.12.0
    Checking objc2-foundation v0.3.2
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking once_cell v1.21.4
    Checking raw-window-handle v0.6.2
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking objc2-quartz-core v0.3.2
    Checking objc2-app-kit v0.2.2
    Checking core-graphics v0.23.2
    Checking objc2-core-graphics v0.3.2
    Checking cursor-icon v1.2.0
    Checking dpi v0.1.2
    Checking smol_str v0.2.2
    Checking softbuffer v0.4.8
    Checking url v2.5.8
   Compiling apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3m 51s
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 2
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.48s
```

## test
command: cargo test --locked --profile host-dev --workspace --no-fail-fast
exit: 0
seconds: 772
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

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s

all doctests ran in 0.70s; merged doctests compilation took 0.60s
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
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_check-edc7df856e0460ab)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_compositor-ae7810eff0a36d56)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_engine-ef02a43633a0e326)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.44s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-c71cd6a452a749e5)
engine_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_host-074ddc17e105b656)
test result: ok. 98 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running tests/engine_role.rs (target/host-dev/deps/engine_role-457eb9975becdfe8)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net-4ef8b76f1d4fb414)
test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
     Running ../../testing/native/net_process_ends.rs (target/host-dev/deps/net_process_ends-a494f7f527848640)
net_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_net_process-b4a097b9b486b658)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/net_process_connect_errors.rs (target/host-dev/deps/net_process_connect_errors-07a1cd315af113da)
net_process_connect_errors: every row holds
     Running ../../testing/native/net_process_dns.rs (target/host-dev/deps/net_process_dns-cb488fa8a26066c1)
     Running ../../testing/native/net_process_proxy_auth.rs (target/host-dev/deps/net_process_proxy_auth-2eaf93ef9cd3b472)
net_process_proxy_auth: every row holds
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net_stack-5be7e155bb992a13)
test result: ok. 3453 passed; 0 failed; 26 ignored; 0 measured; 0 filtered out; finished in 1.91s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_sandbox-b0e2672378579136)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_view-5421eabc39cf278e)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_window-cb58af6bbff055df)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_zone-b5c8bf19a70bb495)
test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.44s
     Running unittests src/lib.rs (target/host-dev/deps/cookie_jar-e4277b94bc4de7e4)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/fetch_metadata-3ac7bd0e787d1e71)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/http_cache-78898cb3556d061a)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/mime_sniff-ebe0cae1f728da4b)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/public_suffix-743ef7875cb085b9)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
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
seconds: 13
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3.41s
     Running `target/host-dev/examples/sandbox_probe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=1", Some(Ended(Code(0))), "ok")	"ok"	holds
engine role sealed: exec	Code(126)	Code(0)	holds
network role sealed: exec	Code(126)	Code(0)	holds
Seatbelt: the engine role reads no file	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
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
     Running `target/host-dev/examples/sandbox_probe`
```

## wire
command: bash -c chrome="$(../testing/ci/chrome_for_testing.sh "$1")" \
  && node ../testing/wire_native.mjs --chrome "$chrome" - /Users/runner/work/_temp/cft
exit: 0
seconds: 96
```
   Compiling num-traits v0.2.19
   Compiling stable_deref_trait v1.2.1
   Compiling digest v0.11.3
   Compiling synstructure v0.14.0
   Compiling crypto-bigint v0.7.11
   Compiling ff v0.14.0
   Compiling cpufeatures v0.3.1
   Compiling hmac v0.13.0
   Compiling group v0.14.0
   Compiling inout v0.2.6
   Compiling zerofrom-derive v0.1.8
   Compiling yoke-derive v0.8.4
   Compiling zerofrom v0.1.8
   Compiling zerovec-derive v0.11.7
   Compiling yoke v0.8.4
   Compiling displaydoc v0.2.7
   Compiling der v0.8.3
   Compiling zerovec v0.11.9
   Compiling cfg-if v1.0.5
   Compiling base16ct v1.0.0
   Compiling sec1 v0.8.1
   Compiling tinystr v0.8.5
   Compiling hkdf v0.13.0
   Compiling litemap v0.8.3
   Compiling writeable v0.6.4
   Compiling utf_types v1.0.0
   Compiling utf8_iter v1.1.0
   Compiling icu_locale_core v2.4.0
   Compiling elliptic-curve v0.14.3
   Compiling primefield v0.14.0
   Compiling potential_utf v0.1.6
   Compiling zerotrie v0.2.5
   Compiling cipher v0.5.2
   Compiling universal-hash v0.6.1
   Compiling icu_properties_data v2.3.0
   Compiling icu_normalizer_data v2.3.0
   Compiling icu_provider v2.4.0
   Compiling icu_collections v2.3.0
   Compiling wnaf v0.14.1
   Compiling rfc6979 v0.6.0
   Compiling signature v3.0.0
   Compiling primeorder v0.14.0
   Compiling ecdsa v0.17.0
   Compiling sha2 v0.11.3
   Compiling smallvec v1.16.6
   Compiling icu_normalizer v2.3.0
   Compiling icu_properties v2.3.0
   Compiling polyval v0.7.3
   Compiling aead v0.6.1
   Compiling getrandom v0.4.3
   Compiling public_suffix v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling ghash v0.6.0
   Compiling poly1305 v0.9.1
   Compiling chacha20 v0.10.2
   Compiling aes v0.9.4
   Compiling idna_adapter v1.2.2
   Compiling ctr v0.10.1
   Compiling apiclient-net-stack v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_stack)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling aes-gcm v0.11.1
   Compiling idna v1.1.0
   Compiling chacha20poly1305 v0.11.0
   Compiling p521 v0.14.0
   Compiling p256 v0.14.0
   Compiling p384 v0.14.0
   Compiling base64 v0.22.1
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
   Compiling apiclient-net-process v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net_process)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1m 13s
[native-host] cargo build --locked --profile host-dev -p apiclient-net --example net_send_replay (target /Users/runner/work/APIClient/APIClient/engine/.work/cargo-host-e0a03bccf22d7879cab5f3dffa6589dd, locked with its copies)
   Compiling apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.81s
sandbox control	exec Code(126)	idle Code(0)
Chrome's first connection came 3800 ms after its launch
@PROCESS {"role":"network","zone_pid":26425,"pids":[26427]}
reply	200	h2	2
reply	200	h2	2
connections: A 4 (3 without a request) B 1 (0 without a request); requests: A 2 B 2
0 differences: 0 caused by a managed Chrome policy, 0 not
```

red steps: 0
