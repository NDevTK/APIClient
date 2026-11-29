# host matrix
runner: macOS ARM64 (macos26 20261123.0526.1)
revision: 8fe201c12c1028465ae22976e072be8b2ea2fad8
run: https://github.com/NDevTK/APIClient/actions/runs/46263321980 attempt 1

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
seconds: 0
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --exclude apiclient-net-process --all-targets -- -D warnings
exit: 0
seconds: 48
```
    Checking allocator-api2 v0.2.22
    Checking cobs v0.3.0
    Checking memchr v2.8.3
    Checking bumpalo v3.20.4
   Compiling cranelift-codegen-meta v0.138.0
    Checking gimli v0.33.0
    Checking smallvec v1.16.6
    Checking postcard v1.2.0
    Checking tinystr v0.8.5
    Checking digest v0.10.7
    Checking cranelift-entity v0.138.0
    Checking cpufeatures v0.2.17
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking writeable v0.6.4
    Checking cranelift-bforest v0.138.0
   Compiling find-msvc-tools v0.1.16
   Compiling shlex v2.0.1
    Checking utf_types v1.0.0
    Checking bitflags v2.13.2
   Compiling serde_json v1.0.154
    Checking arbitrary v1.5.0
    Checking litemap v0.8.3
   Compiling rustix v1.1.6
    Checking rustc-hash v2.1.3
    Checking regalloc2 v0.15.3
    Checking cranelift-control v0.138.0
    Checking icu_locale_core v2.4.0
    Checking utf8_iter v1.1.0
   Compiling cc v1.12.0
   Compiling cranelift-codegen v0.138.0
    Checking sha2 v0.10.9
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
    Checking semver v1.0.28
   Compiling wasmtime v51.0.0
    Checking wasmparser v0.263.0
    Checking icu_provider v2.4.0
    Checking icu_collections v2.4.0
    Checking termcolor v1.4.1
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
    Checking object v0.40.0
    Checking wasmprinter v0.263.0
   Compiling async-trait v0.1.92
    Checking apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
    Checking either v1.19.0
    Checking wasmtime-internal-component-util v51.0.0
    Checking icu_properties v2.4.0
    Checking icu_normalizer v2.4.0
    Checking wasmtime-environ v51.0.0
    Checking apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling ref-cast v1.0.27
    Checking mach2 v0.6.0
    Checking idna_adapter v1.2.2
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
    Checking errno v0.3.15
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking idna v1.1.0
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking itoa v1.0.19
    Checking once_cell v1.21.4
    Checking url v2.5.8
    Checking base64 v0.22.1
    Checking mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
    Checking apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
    Checking public_suffix v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/public_suffix)
    Checking apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
    Checking http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
    Checking fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Checking apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
    Checking apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 47.32s
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 0
seconds: 140
```
test tests::vary_and_invalidation ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/host-dev/deps/mime_sniff-19ee5eb570c60d40)

running 2 tests
test tests::parse_and_serialize ... ok
test tests::computed_types ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/host-dev/deps/public_suffix-b2b8f6e3cd49cba9)

running 2 tests
test tests::rows ... ok
test tests::tables_are_sorted ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_check

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_engine

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_net

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_sandbox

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
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_check-1d4d09cc48748205)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_engine-46f3b00a655232d6)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-77aaa937fdcb05c7)
engine_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_host-c31d3aea1bbb2aae)
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/engine_role.rs (target/host-dev/deps/engine_role-1e105769fee8f80b)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net-2d2cf1f213e960c5)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/net_process_ends.rs (target/host-dev/deps/net_process_ends-d5df47491e31b70e)
net_process_ends: every row holds
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_sandbox-df947893cc3a2599)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_zone-6a79d8f759090a7f)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/cookie_jar-9f0895300c134dc3)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/fetch_metadata-d7d71c41b64fc98c)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/http_cache-6c38a17686d24b05)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/mime_sniff-19ee5eb570c60d40)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/public_suffix-b2b8f6e3cd49cba9)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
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
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 0
seconds: 6
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.40s
     Running `target/host-dev/examples/sandbox_probe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
engine role sealed: exec	Code(126)	Code(0)	holds
network role sealed: exec	Code(126)	Code(0)	holds
Seatbelt: the engine role reads no file	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: the network role reads the file its spawn grants and no other	("granted=0 ungranted=1 tcp=0 udp=0 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: TCP connect, refused to the engine role and made by the network role	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=0 udp=0 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: UDP send, refused to the engine role and made by the network role	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=0 udp=0 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: bind, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=0 udp=0 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: a signal to another process, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=0 udp=0 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: fork, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=0 udp=0 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
a sandbox ends with its spawner	"spawner ended at once: ended; after its lockdown: ended"	"alive=true,true"	holds
the program's signal and its exit	Terminated(6)	(Code(0), Code(0))	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
```
ran:
```
     Running `target/host-dev/examples/sandbox_probe`
```

red steps: 0
