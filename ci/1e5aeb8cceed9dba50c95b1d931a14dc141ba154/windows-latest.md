# host matrix
runner: Windows X64 (win25-vs2026 20261123.321.1)
revision: 1e5aeb8cceed9dba50c95b1d931a14dc141ba154
run: https://github.com/NDevTK/APIClient/actions/runs/46212262374 attempt 1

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
exit: 0
seconds: 182
```
    Checking block-buffer v0.10.4
    Checking crypto-common v0.1.7
    Checking cranelift-entity v0.138.0
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
    Checking fnv v1.0.7
    Checking hashbrown v0.16.1
    Checking allocator-api2 v0.2.22
    Checking memchr v2.8.3
    Checking bumpalo v3.20.4
    Checking gimli v0.33.0
    Checking cranelift-bforest v0.138.0
    Checking digest v0.10.7
    Checking postcard v1.2.0
    Checking tinystr v0.8.5
    Checking writeable v0.6.4
   Compiling serde_json v1.0.154
   Compiling libc v0.2.191
    Checking litemap v0.8.3
   Compiling find-msvc-tools v0.1.16
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking cpufeatures v0.2.17
    Checking rustc-hash v2.1.3
    Checking arbitrary v1.5.0
    Checking utf_types v1.0.0
   Compiling shlex v2.0.1
   Compiling cc v1.12.0
    Checking cranelift-control v0.138.0
    Checking utf8_iter v1.1.0
    Checking regalloc2 v0.15.3
    Checking sha2 v0.10.9
    Checking icu_locale_core v2.4.0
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
    Checking either v1.19.0
    Checking apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
    Checking wasmtime-internal-component-util v51.0.0
    Checking wasmtime-environ v51.0.0
    Checking icu_properties v2.4.0
    Checking icu_normalizer v2.4.0
    Checking apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling ref-cast v1.0.27
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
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
    Checking base64 v0.22.1
    Checking mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
    Checking apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
    Checking public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
    Checking apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
    Checking apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
    Checking http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
    Checking fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
    Checking apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3m 00s
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 101
seconds: 744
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
    `-p apiclient-engine --test engine_process_ends`
```
reasons:
```
130-stand-in output
131-@PROCESS {"role":"engine","zone_pid":7248,"pids":[1560]}
132-stand-in output
133:@E {"phase":"assert","cond":"panic","at":"engine\\..\\..\\testing\\native\\engine_process_ends.rs:205","reason":"assertion `left == right` failed: \n  left: Code(101)\n right: Terminated(-1073740791)"}
134:error: test failed, to rerun pass `-p apiclient-engine --test engine_process_ends`
135-     Running unittests src\main.rs (target\host-dev\deps\apiclient_host-61af189ac89543cb.exe)
136-
137-running 2 tests
138-test registry::tests::origin_agent_cluster ... ok
139-test registry::tests::keys_and_askers ... ok
140-
141-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
142-
143-     Running tests\engine_role.rs (target\host-dev\deps\engine_role-f7f79f8a88e6610b.exe)
144-
145-running 1 test
146-test the_engine_role_starts_seals_and_ends ... ok
147-
148-test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
149-
150-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-3556ffc71323551b.exe)
151-
152-running 2 tests
153-test protocol::tests::round_trips ... ok
154-test protocol::tests::refusals ... ok
155-
156-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
157-
158-     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-f274f69c4c3eebdb.exe)
159-@PROCESS {"role":"network","zone_pid":9108,"pids":[2508]}
--
287-
288-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
289-
290:error: 1 target failed:
291-    `-p apiclient-engine --test engine_process_ends`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 1
seconds: 8
```
   Compiling windows-sys v0.61.2
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 5.58s
     Running `target\host-dev\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
engine role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("5", Code(0))	0	holds
win32k lockdown: user32.dll does not load	("1114", Code(0))	0	holds
alternate desktop	("", Terminated(-1073740791))	"Default"	REFUSED
error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```
reasons:
```
9-restricted token: a file only the user may read	("5", Code(0))	0	holds
10-win32k lockdown: user32.dll does not load	("1114", Code(0))	0	holds
11-alternate desktop	("", Terminated(-1073740791))	"Default"	REFUSED
12:error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```

red steps: 2
