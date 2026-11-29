# host matrix
runner: macOS ARM64 (macos26 20261123.0526.1)
revision: 1e5aeb8cceed9dba50c95b1d931a14dc141ba154
run: https://github.com/NDevTK/APIClient/actions/runs/46212262374 attempt 1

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
seconds: 51
```
    Checking hashbrown v0.16.1
    Checking memchr v2.8.3
    Checking cobs v0.3.0
    Checking bumpalo v3.20.4
    Checking gimli v0.33.0
    Checking tinystr v0.8.5
   Compiling cranelift-codegen-meta v0.138.0
    Checking digest v0.10.7
    Checking smallvec v1.16.6
    Checking postcard v1.2.0
    Checking cpufeatures v0.2.17
    Checking cranelift-entity v0.138.0
   Compiling rustix v1.1.6
    Checking cranelift-bforest v0.138.0
    Checking litemap v0.8.3
    Checking writeable v0.6.4
    Checking bitflags v2.13.2
    Checking arbitrary v1.5.0
   Compiling shlex v2.0.1
    Checking rustc-hash v2.1.3
   Compiling serde_json v1.0.154
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking utf_types v1.0.0
   Compiling find-msvc-tools v0.1.16
    Checking cranelift-control v0.138.0
    Checking utf8_iter v1.1.0
   Compiling cc v1.12.0
    Checking regalloc2 v0.15.3
    Checking icu_locale_core v2.4.0
   Compiling cranelift-codegen v0.138.0
    Checking sha2 v0.10.9
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
    Checking semver v1.0.28
    Checking wasmparser v0.263.0
   Compiling wasmtime v51.0.0
    Checking icu_provider v2.4.0
    Checking icu_collections v2.4.0
    Checking leb128fmt v0.1.0
    Checking termcolor v1.4.1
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
    Checking rayon v1.12.0
    Checking idna v1.1.0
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
    Checking fetch_metadata v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
    Checking http_cache v0.0.0 (/Users/runner/work/APIClient/APIClient/host/modules/http_cache)
    Checking cranelift-frontend v0.138.0
    Checking cranelift-native v0.138.0
    Checking apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
    Checking apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 50.25s
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 101
seconds: 138
```
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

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

error: 1 target failed:
    `-p apiclient-host --test engine_role`
```
reasons:
```
138-     Running tests/engine_role.rs (target/host-dev/deps/engine_role-1e105769fee8f80b)
139-
140-running 1 test
141:test the_engine_role_starts_seals_and_ends ... FAILED
142-
143:failures:
144-
145----- the_engine_role_starts_seals_and_ends stdout ----
146-
147:thread 'the_engine_role_starts_seals_and_ends' (52056) panicked at tests/engine_role.rs:17:9:
148-the macOS backend's residual did not refuse: @E {"phase":"assert","cond":"panic","at":"sandbox/src/macos/mod.rs:60","reason":"the macOS sandbox backend is unbuilt: build a Seatbelt profile per role, following Chromium's sandbox/mac"}
149-
150-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
151-
152-
153:failures:
154-    the_engine_role_starts_seals_and_ends
155-
156:test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
157-
158:error: test failed, to rerun pass `-p apiclient-host --test engine_role`
159-     Running unittests src/lib.rs (target/host-dev/deps/apiclient_net-2d2cf1f213e960c5)
160-
161-running 2 tests
162-test protocol::tests::refusals ... ok
163-test protocol::tests::round_trips ... ok
164-
165-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
166-
167-     Running ../../testing/native/net_process_ends.rs (target/host-dev/deps/net_process_ends-d5df47491e31b70e)
168-net_process_ends: refused: the macOS sandbox backend (a Seatbelt profile per role, following Chromium's sandbox/mac) is unbuilt, so no sandboxed process starts on macOS
169-     Running unittests src/lib.rs (target/host-dev/deps/apiclient_sandbox-df947893cc3a2599)
170-
171-running 3 tests
172-test frame::tests::an_oversized_length_is_refused_before_its_payload ... ok
173-test frame::tests::a_stream_ending_inside_a_frame_is_refused ... ok
174-test frame::tests::frames_split_anywhere_arrive_whole_and_in_order ... ok
175-
176-test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
177-
178-     Running unittests src/lib.rs (target/host-dev/deps/apiclient_zone-6a79d8f759090a7f)
179-
180-running 6 tests
181-test chrome_request::tests::measured_preflight_order ... ok
182-test cors::tests::check ... ok
183-test chrome_request::tests::measured_orders ... ok
--
294-
295-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
296-
297:error: 1 target failed:
298-    `-p apiclient-host --test engine_role`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 1
seconds: 1
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.15s
     Running `target/host-dev/examples/sandbox_probe`
sandbox probe: refused: the macOS sandbox backend (a Seatbelt profile per role, following Chromium's sandbox/mac) is unbuilt, so no sandboxed process starts on macOS
```
reasons:
```
```

red steps: 2
