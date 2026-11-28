# host matrix
runner: macOS ARM64 (macos26 20261123.0526.1)
revision: f54b149d4eac62bb61a951569fd283199ffd4984
run: https://github.com/NDevTK/APIClient/actions/runs/46198660139 attempt 1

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
seconds: 1
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --exclude apiclient-net-process --all-targets -- -D warnings
exit: 0
seconds: 53
```
    Checking tinystr v0.8.5
    Checking cobs v0.3.0
    Checking crypto-common v0.1.7
    Checking block-buffer v0.10.4
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
    Checking allocator-api2 v0.2.22
    Checking smallvec v1.16.6
   Compiling cranelift-codegen-meta v0.138.0
    Checking memchr v2.8.3
    Checking litemap v0.8.3
    Checking writeable v0.6.4
    Checking utf_types v1.0.0
    Checking fnv v1.0.7
    Checking cranelift-entity v0.138.0
    Checking hashbrown v0.16.1
    Checking icu_locale_core v2.4.0
    Checking utf8_iter v1.1.0
    Checking cranelift-bforest v0.138.0
    Checking gimli v0.33.0
    Checking postcard v1.2.0
    Checking bumpalo v3.20.4
    Checking digest v0.10.7
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
    Checking cpufeatures v0.2.17
   Compiling rustix v1.1.6
    Checking arbitrary v1.5.0
    Checking bitflags v2.13.2
   Compiling shlex v2.0.1
   Compiling find-msvc-tools v0.1.16
   Compiling serde_json v1.0.154
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking rustc-hash v2.1.3
    Checking regalloc2 v0.15.3
    Checking cranelift-control v0.138.0
   Compiling cc v1.12.0
    Checking icu_provider v2.4.0
   Compiling cranelift-codegen v0.138.0
    Checking sha2 v0.10.9
    Checking icu_collections v2.4.0
    Checking semver v1.0.28
    Checking wasmparser v0.263.0
   Compiling wasmtime v51.0.0
    Checking termcolor v1.4.1
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
    Checking object v0.40.0
    Checking icu_normalizer v2.4.0
    Checking icu_properties v2.4.0
    Checking wasmprinter v0.263.0
   Compiling async-trait v0.1.92
    Checking wasmtime-internal-component-util v51.0.0
    Checking either v1.19.0
    Checking wasmtime-environ v51.0.0
    Checking idna_adapter v1.2.2
    Checking mach2 v0.6.0
    Checking apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
    Checking percent-encoding v2.3.2
    Checking apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Checking form_urlencoded v1.2.3
    Checking idna v1.1.0
    Checking itertools v0.14.0
    Checking errno v0.3.15
    Checking itoa v1.0.19
    Checking url v2.5.8
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking mime_sniff v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/mime_sniff)
    Checking base64 v0.22.1
    Checking once_cell v1.21.4
    Checking apiclient-zone v0.0.0 (/Users/runner/work/APIClient/APIClient/host/zone)
    Checking public_suffix v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/public_suffix)
    Checking apiclient-net v0.0.0 (/Users/runner/work/APIClient/APIClient/host/net)
    Checking cookie_jar v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/cookie_jar)
    Checking fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Checking apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
    Checking apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 53.28s
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 101
seconds: 101
```
running 2 tests
test chrome_rows::controls ... ok
test chrome_rows::chrome_155_rows ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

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

   Doc-tests mime_sniff

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests public_suffix

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 3 targets failed:
    `-p apiclient-engine --lib`
    `-p apiclient-engine --test engine_process_ends`
    `-p apiclient-net --test net_process_ends`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 134
seconds: 0
```
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.24s
     Running `target/host-dev/examples/sandbox_probe`

thread 'main' (27962) panicked at sandbox/../../testing/native/sandbox_probe.rs:638:5:
the sandbox probe has a Linux and a Windows backend; this target has no sandbox backend
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
```

red steps: 2
