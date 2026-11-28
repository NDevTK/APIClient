# host matrix
runner: Linux X64 (ubuntu26 20261122.9.1)
revision: 274efe0bc4685088e50c360239a580133f66d1e9
run: https://github.com/NDevTK/APIClient/actions/runs/46188245664 attempt 1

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
seconds: 98
```
   Compiling crossbeam-deque v0.8.8
    Checking cfg-if v1.0.5
    Checking equivalent v1.0.3
    Checking indexmap v2.14.2
   Compiling rustix v1.1.6
   Compiling rayon-core v1.13.0
   Compiling wasmtime-internal-unwinder v51.0.0
    Checking cobs v0.3.0
    Checking cranelift-entity v0.138.0
    Checking crypto-common v0.1.7
    Checking block-buffer v0.10.4
    Checking tinystr v0.8.5
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
    Checking litemap v0.8.3
    Checking hashbrown v0.16.1
    Checking bitflags v2.13.2
    Checking writeable v0.6.4
    Checking allocator-api2 v0.2.22
    Checking fnv v1.0.7
    Checking utf_types v1.0.0
    Checking bumpalo v3.20.4
    Checking utf8_iter v1.1.0
    Checking gimli v0.33.0
    Checking icu_locale_core v2.4.0
    Checking digest v0.10.7
    Checking cranelift-bforest v0.138.0
    Checking postcard v1.2.0
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
    Checking cpufeatures v0.2.17
    Checking rustc-hash v2.1.3
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking arbitrary v1.5.0
   Compiling shlex v2.0.1
   Compiling find-msvc-tools v0.1.16
    Checking cranelift-control v0.138.0
   Compiling cc v1.12.0
    Checking regalloc2 v0.15.3
    Checking sha2 v0.10.9
    Checking icu_provider v2.4.0
    Checking icu_collections v2.4.0
    Checking semver v1.0.28
    Checking wasmparser v0.263.0
   Compiling wasmtime v51.0.0
    Checking memchr v2.8.3
    Checking termcolor v1.4.1
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
    Checking wasmprinter v0.263.0
    Checking object v0.40.0
    Checking icu_properties v2.4.0
    Checking icu_normalizer v2.4.0
   Compiling async-trait v0.1.92
    Checking wasmtime-internal-component-util v51.0.0
    Checking either v1.19.0
    Checking wasmtime-environ v51.0.0
    Checking idna_adapter v1.2.2
    Checking percent-encoding v2.3.2
    Checking linux-raw-sys v0.12.1
    Checking form_urlencoded v1.2.3
    Checking idna v1.1.0
    Checking itertools v0.14.0
    Checking cranelift-frontend v0.138.0
    Checking cranelift-native v0.138.0
    Checking apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
    Checking url v2.5.8
    Checking rayon v1.12.0
    Checking memfd v0.6.6
    Checking apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking once_cell v1.21.4
    Checking apiclient-zone v0.0.0 (/home/runner/work/APIClient/APIClient/host/zone)
    Checking apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
    Checking apiclient-engine v0.0.0 (/home/runner/work/APIClient/APIClient/host/engine)
    Checking public_suffix v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/public_suffix)
    Checking base64 v0.22.1
    Checking cookie_jar v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/cookie_jar)
    Checking apiclient-host v0.0.0 (/home/runner/work/APIClient/APIClient/host)
    Checking fetch_metadata v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1m 37s
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process
exit: 0
seconds: 190
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/host-dev/deps/apiclient_zone-102948e766c79fb6)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/host-dev/deps/cookie_jar-341059fc290a8e70)

running 2 tests
test parse::tests::dates ... ok
test chrome_rows::chrome_155_rows ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/host-dev/deps/fetch_metadata-42d1b0727534fce5)

running 2 tests
test chrome_rows::controls ... ok
test chrome_rows::chrome_155_rows ... ok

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

   Doc-tests public_suffix

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 134
seconds: 2
```
   Compiling libc v0.2.191
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.31s
     Running `target/host-dev/examples/sandbox_probe`
landlock ABI	Some(8)
@E {"phase":"assert","cond":"panic","at":"sandbox/src/linux/landlock.rs:80","reason":"landlock_restrict_self failed: Operation not permitted (os error 1)"}
@E {"phase":"assert","cond":"panic","at":"sandbox/src/linux/landlock.rs:80","reason":"landlock_restrict_self failed: Operation not permitted (os error 1)"}
@E {"phase":"assert","cond":"panic","at":"sandbox/src/linux/landlock.rs:80","reason":"landlock_restrict_self failed: Operation not permitted (os error 1)"}
@E {"phase":"assert","cond":"panic","at":"sandbox/src/linux/landlock.rs:80","reason":"landlock_restrict_self failed: Operation not permitted (os error 1)"}
@E {"phase":"assert","cond":"panic","at":"sandbox/src/linux/landlock.rs:80","reason":"landlock_restrict_self failed: Operation not permitted (os error 1)"}
@E {"phase":"sandbox","reason":"setgroups deny failed"}
@E {"phase":"assert","cond":"panic","at":"sandbox/../../testing/native/sandbox_probe.rs:290","reason":"the report: Os { code: 104, kind: ConnectionReset, message: \"Connection reset by peer\" }"}
```

red steps: 1
