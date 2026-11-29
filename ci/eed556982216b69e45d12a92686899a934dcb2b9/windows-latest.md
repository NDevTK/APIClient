# host matrix
runner: Windows X64 (win25-vs2026 20261123.321.1)
revision: eed556982216b69e45d12a92686899a934dcb2b9
run: https://github.com/NDevTK/APIClient/actions/runs/46224470852 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 0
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
seconds: 2
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --exclude apiclient-net-process --all-targets -- -D warnings
exit: 101
seconds: 228
```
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
    Checking wasmprinter v0.263.0
    Checking object v0.40.0
   Compiling async-trait v0.1.92
    Checking wasmtime-internal-component-util v51.0.0
    Checking apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
    Checking either v1.19.0
    Checking wasmtime-environ v51.0.0
    Checking icu_normalizer v2.4.0
    Checking icu_properties v2.4.0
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
    Checking itoa v1.0.19
    Checking once_cell v1.21.4
    Checking url v2.5.8
    Checking mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
    Checking base64 v0.22.1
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
error: unreachable expression
   --> src\main.rs:312:5
    |
311 |     let inst = panic!("the native engine vehicle is built on Linux only ({pump:p}, {limits:?})");
    |                --------------------------------------------------------------------------------- any code following this expression is unreachable
312 |     (inst, digest)
    |     ^^^^^^^^^^^^^^ unreachable expression
    |
    = note: `-D unreachable-code` implied by `-D warnings`
    = help: to override `-D warnings` add `#[allow(unreachable_code)]`

error: unused variable: `inst`
   --> src\main.rs:311:9
    |
311 |     let inst = panic!("the native engine vehicle is built on Linux only ({pump:p}, {limits:?})");
    |         ^^^^ help: if this is intentional, prefix it with an underscore: `_inst`
    |
    = note: `-D unused-variables` implied by `-D warnings`
    = help: to override `-D warnings` add `#[allow(unused_variables)]`

error: sub-expression diverges
   --> src\main.rs:311:16
    |
311 |     let inst = panic!("the native engine vehicle is built on Linux only ({pump:p}, {limits:?})");
    |                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#diverging_sub_expression
    = note: `-D clippy::diverging-sub-expression` implied by `-D warnings`
    = help: to override `-D warnings` add `#[allow(clippy::diverging_sub_expression)]`

error: could not compile `apiclient-host` (bin "apiclient-host" test) due to 3 previous errors
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
273-    Checking fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
274-    Checking http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
275-    Checking apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
276:error: unreachable expression
277-   --> src\main.rs:312:5
278-    |
279-311 |     let inst = panic!("the native engine vehicle is built on Linux only ({pump:p}, {limits:?})");
280-    |                --------------------------------------------------------------------------------- any code following this expression is unreachable
281-312 |     (inst, digest)
282-    |     ^^^^^^^^^^^^^^ unreachable expression
283-    |
284-    = note: `-D unreachable-code` implied by `-D warnings`
285-    = help: to override `-D warnings` add `#[allow(unreachable_code)]`
286-
287:error: unused variable: `inst`
288-   --> src\main.rs:311:9
289-    |
290-311 |     let inst = panic!("the native engine vehicle is built on Linux only ({pump:p}, {limits:?})");
291-    |         ^^^^ help: if this is intentional, prefix it with an underscore: `_inst`
292-    |
293-    = note: `-D unused-variables` implied by `-D warnings`
294-    = help: to override `-D warnings` add `#[allow(unused_variables)]`
295-
296:error: sub-expression diverges
297-   --> src\main.rs:311:16
298-    |
299-311 |     let inst = panic!("the native engine vehicle is built on Linux only ({pump:p}, {limits:?})");
300-    |                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
301-    |
302-    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#diverging_sub_expression
303-    = note: `-D clippy::diverging-sub-expression` implied by `-D warnings`
304-    = help: to override `-D warnings` add `#[allow(clippy::diverging_sub_expression)]`
305-
306:error: could not compile `apiclient-host` (bin "apiclient-host" test) due to 3 previous errors
307-warning: build failed, waiting for other jobs to finish...
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 0
seconds: 1026
```
test tests::vary_and_invalidation ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src\lib.rs (target\host-dev\deps\mime_sniff-b1261d117e521125.exe)

running 2 tests
test tests::computed_types ... ok
test tests::parse_and_serialize ... ok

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

```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 1
seconds: 10
```
   Compiling windows-sys v0.61.2
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 7.61s
     Running `target\host-dev\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
engine role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("5", Code(0))	0	holds
lockdown token: a file Users may read	("5", Code(0))	("0", Code(0))	holds
win32k lockdown: user32.dll does not load	("1114", Code(0))	("1114", Code(0))	REFUSED
alternate desktop	("user32 load failed: A dynamic link library (DLL) initialization routine failed. (os error 1114)|user32 load failed: Not enough memory resources are available to process this command. (os error 8)", Code(0))	"Default"	REFUSED
error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```
reasons:
```
10-lockdown token: a file Users may read	("5", Code(0))	("0", Code(0))	holds
11-win32k lockdown: user32.dll does not load	("1114", Code(0))	("1114", Code(0))	REFUSED
12-alternate desktop	("user32 load failed: A dynamic link library (DLL) initialization routine failed. (os error 1114)|user32 load failed: Not enough memory resources are available to process this command. (os error 8)", Code(0))	"Default"	REFUSED
13:error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```

red steps: 2
