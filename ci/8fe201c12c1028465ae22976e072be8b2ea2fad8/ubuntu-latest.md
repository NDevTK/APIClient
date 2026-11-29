# host matrix
runner: Linux X64 (ubuntu26 20261122.9.1)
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
host: x86_64-unknown-linux-gnu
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
seconds: 155
```
    Checking cranelift-entity v0.138.0
    Checking block-buffer v0.10.4
    Checking crypto-common v0.1.7
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
    Checking allocator-api2 v0.2.22
    Checking hashbrown v0.16.1
    Checking fnv v1.0.7
    Checking bitflags v2.13.2
    Checking memchr v2.8.3
    Checking gimli v0.33.0
    Checking bumpalo v3.20.4
    Checking cranelift-bforest v0.138.0
    Checking digest v0.10.7
    Checking postcard v1.2.0
    Checking tinystr v0.8.5
    Checking cpufeatures v0.2.17
   Compiling serde_json v1.0.154
    Checking arbitrary v1.5.0
    Checking rustc-hash v2.1.3
    Checking writeable v0.6.4
   Compiling find-msvc-tools v0.1.16
    Checking utf_types v1.0.0
    Checking litemap v0.8.3
   Compiling shlex v2.0.1
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling cc v1.12.0
    Checking icu_locale_core v2.4.0
    Checking utf8_iter v1.1.0
    Checking regalloc2 v0.15.3
    Checking cranelift-control v0.138.0
    Checking sha2 v0.10.9
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
    Checking semver v1.0.28
    Checking wasmparser v0.263.0
    Checking icu_provider v2.4.0
    Checking icu_collections v2.4.0
   Compiling wasmtime v51.0.0
    Checking termcolor v1.4.1
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
    Checking wasmprinter v0.263.0
    Checking object v0.40.0
   Compiling async-trait v0.1.92
    Checking apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
    Checking either v1.19.0
    Checking wasmtime-internal-component-util v51.0.0
    Checking wasmtime-environ v51.0.0
    Checking icu_properties v2.4.0
    Checking icu_normalizer v2.4.0
    Checking apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling ref-cast v1.0.27
    Checking linux-raw-sys v0.12.1
    Checking cranelift-frontend v0.138.0
    Checking cranelift-native v0.138.0
    Checking idna_adapter v1.2.2
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking idna v1.1.0
    Checking rayon v1.12.0
    Checking memfd v0.6.6
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking once_cell v1.21.4
    Checking itoa v1.0.19
    Checking url v2.5.8
    Checking base64 v0.22.1
    Checking mime_sniff v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/mime_sniff)
    Checking apiclient-zone v0.0.0 (/home/runner/work/APIClient/APIClient/host/zone)
    Checking public_suffix v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/public_suffix)
    Checking apiclient-engine v0.0.0 (/home/runner/work/APIClient/APIClient/host/engine)
    Checking apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cookie_jar v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/cookie_jar)
    Checking http_cache v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/http_cache)
    Checking fetch_metadata v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
    Checking apiclient-host v0.0.0 (/home/runner/work/APIClient/APIClient/host)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2m 34s
```

## apparmor profile
command: sudo bash sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/host/target/host-dev/**
exit: 0
seconds: 0
```
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 0
seconds: 660
```
test tests::vary_and_invalidation ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/host-dev/deps/mime_sniff-cefd7646129bd5f2)

running 2 tests
test tests::parse_and_serialize ... ok
test tests::computed_types ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/host-dev/deps/public_suffix-0b01462b637a1141)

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
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_check-b68580be4a2e242d)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_engine-5ea0477a7c82e73a)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-13ea056ce05d04ff)
engine_process_ends: every row holds
     Running unittests src/main.rs (target/host-dev/deps/apiclient_host-f22c15b752f702df)
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/engine_role.rs (target/host-dev/deps/engine_role-c494df3e00d6406f)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net-2af9817926df5669)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/net_process_ends.rs (target/host-dev/deps/net_process_ends-e2030b8886f7bac6)
net_process_ends: every row holds
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_sandbox-b5d5ce0ef9791b1a)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_zone-7be89757216039ff)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/cookie_jar-341059fc290a8e70)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/fetch_metadata-42d1b0727534fce5)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/http_cache-a30e8b11c3e596e1)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/mime_sniff-cefd7646129bd5f2)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src/lib.rs (target/host-dev/deps/public_suffix-0b01462b637a1141)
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
seconds: 7
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.89s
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
engine role sealed: exec	Terminated(31)	Code(0)	holds
network role sealed: exec	Terminated(31)	Code(0)	holds
namespaces: pid 2 under an init, uid 0 mapped, no capabilities	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=0 tcp=0 capeff=0"	holds
network namespace	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=0 tcp=0 capeff=0"	holds
empty root	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=0 tcp=0 capeff=0"	holds
init reports the program's exit	Code(0)	Code(0)	holds
init reports the program's signal	Terminated(6)	Code(0)	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
```
ran:
```
     Running `target/host-dev/examples/sandbox_probe`
```

red steps: 0
