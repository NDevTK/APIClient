# host matrix
runner: Windows X64 (win25-vs2026 20261123.321.1)
revision: 001c8ebf704c7cfb6200cafc66a717ed004def29
run: https://github.com/NDevTK/APIClient/actions/runs/46234000582 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 1
```
rustc 1.97.0 (2d8144b78 2026-07-07)
binary: rustc
commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3
commit-date: 2026-07-07
host: x86_64-pc-windows-msvc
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
exit: 101
seconds: 198
```
    Checking writeable v0.6.4
   Compiling serde_json v1.0.154
   Compiling shlex v2.0.1
    Checking arbitrary v1.5.0
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling find-msvc-tools v0.1.16
   Compiling libc v0.2.191
    Checking rustc-hash v2.1.3
    Checking litemap v0.8.3
    Checking icu_locale_core v2.4.0
    Checking regalloc2 v0.15.3
   Compiling cc v1.12.0
    Checking cranelift-control v0.138.0
    Checking utf8_iter v1.1.0
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
    Checking winapi-util v0.1.11
    Checking semver v1.0.28
    Checking bitflags v2.13.2
    Checking wasmparser v0.263.0
    Checking termcolor v1.4.1
    Checking icu_provider v2.4.0
    Checking icu_collections v2.4.0
   Compiling wasmtime v51.0.0
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
    Checking object v0.40.0
    Checking wasmprinter v0.263.0
   Compiling async-trait v0.1.92
    Checking either v1.19.0
    Checking wasmtime-internal-component-util v51.0.0
    Checking apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
    Checking wasmtime-environ v51.0.0
    Checking icu_properties v2.4.0
    Checking icu_normalizer v2.4.0
    Checking apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling ref-cast v1.0.27
    Checking cranelift-frontend v0.138.0
    Checking cranelift-native v0.138.0
    Checking idna_adapter v1.2.2
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking idna v1.1.0
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking once_cell v1.21.4
    Checking itoa v1.0.19
    Checking url v2.5.8
    Checking base64 v0.22.1
    Checking mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
    Checking apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
    Checking public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
    Checking apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
    Checking apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
    Checking fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
    Checking http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
    Checking apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
error: field `0` is never read
  --> src\session.rs:53:12
   |
53 |     Native(PathBuf),
   |     ------ ^^^^^^^
   |     |
   |     field in this variant
   |
   = note: `-D dead-code` implied by `-D warnings`
   = help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`
help: consider changing the field to be of unit type to suppress this warning while preserving the field numbering, or remove the field
   |
53 -     Native(PathBuf),
53 +     Native(()),
   |

error: could not compile `apiclient-host` (bin "apiclient-host" test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
273-    Checking fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
274-    Checking http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
275-    Checking apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
276:error: field `0` is never read
277-  --> src\session.rs:53:12
278-   |
279-53 |     Native(PathBuf),
280-   |     ------ ^^^^^^^
281-   |     |
282-   |     field in this variant
283-   |
284-   = note: `-D dead-code` implied by `-D warnings`
285-   = help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`
286-help: consider changing the field to be of unit type to suppress this warning while preserving the field numbering, or remove the field
287-   |
288-53 -     Native(PathBuf),
289-53 +     Native(()),
290-   |
291-
292:error: could not compile `apiclient-host` (bin "apiclient-host" test) due to 1 previous error
293-warning: build failed, waiting for other jobs to finish...
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 101
seconds: 1026
```
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src\lib.rs (target\host-dev\deps\mime_sniff-b1261d117e521125.exe)

running 2 tests
test tests::parse_and_serialize ... ok
test tests::computed_types ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src\lib.rs (target\host-dev\deps\public_suffix-22202f92e5ba9192.exe)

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
    `-p apiclient-net --test net_process_ends`
```
reasons:
```
179-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
180-
181-     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-e764e27774eb5e99.exe)
182:@E {"phase":"assert","cond":"panic","at":"sandbox\\src\\windows\\spawn.rs:639","reason":"CreateProcessAsUserW failed: The system could not find the environment option that was entered. (os error 203)"}
183:error: test failed, to rerun pass `-p apiclient-net --test net_process_ends`
184-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-2d09f164f68d7bc8.exe)
185-
186-running 3 tests
187-test frame::tests::an_oversized_length_is_refused_before_its_payload ... ok
188-test frame::tests::a_stream_ending_inside_a_frame_is_refused ... ok
189-test frame::tests::frames_split_anywhere_arrive_whole_and_in_order ... ok
190-
191-test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
192-
193-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_zone-ed5afea893524d4f.exe)
194-
195-running 7 tests
196-test chrome_request::tests::measured_preflight_order ... ok
197-test chrome_request::tests::measured_orders ... ok
198-test cors::tests::check ... ok
199-test cors_preflight::tests::judgement_and_cache ... ok
200-test pending::tests::a_line_and_its_refusals ... ok
201-test pending::tests::content ... ok
202-test xhr_send::tests::grammar ... ok
203-
204-test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
205-
206-     Running unittests src\lib.rs (target\host-dev\deps\cookie_jar-7e837fe6f6dd7aaa.exe)
207-
208-running 3 tests
--
310-
311-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
312-
313:error: 1 target failed:
314-    `-p apiclient-net --test net_process_ends`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 127
seconds: 9
```
   Compiling windows-sys v0.61.2
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 7.05s
     Running `target\host-dev\examples\sandbox_probe.exe`
@E {"phase":"assert","cond":"panic","at":"sandbox\\src\\windows\\spawn.rs:639","reason":"CreateProcessAsUserW failed: The system could not find the environment option that was entered. (os error 203)"}
error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 0xc0000409, STATUS_STACK_BUFFER_OVERRUN)
```
reasons:
```
2-   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
3-    Finished `host-dev` profile [optimized + debuginfo] target(s) in 7.05s
4-     Running `target\host-dev\examples\sandbox_probe.exe`
5:@E {"phase":"assert","cond":"panic","at":"sandbox\\src\\windows\\spawn.rs:639","reason":"CreateProcessAsUserW failed: The system could not find the environment option that was entered. (os error 203)"}
6:error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 0xc0000409, STATUS_STACK_BUFFER_OVERRUN)
```

red steps: 3
