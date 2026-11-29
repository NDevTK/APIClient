# host matrix
runner: Windows X64 (win25-vs2026 20261123.321.1)
revision: db16e32160cb306a405e013c3abcf8966d9f5b32
run: https://github.com/NDevTK/APIClient/actions/runs/46209590053 attempt 1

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
seconds: 1
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --exclude apiclient-net-process --all-targets -- -D warnings
exit: 0
seconds: 169
```
   Compiling rayon-core v1.13.0
   Compiling zmij v1.0.23
   Compiling wasmtime-internal-unwinder v51.0.0
    Checking cobs v0.3.0
    Checking cranelift-entity v0.138.0
    Checking block-buffer v0.10.4
    Checking crypto-common v0.1.7
    Checking tinystr v0.8.5
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
    Checking memchr v2.8.3
    Checking litemap v0.8.3
    Checking writeable v0.6.4
    Checking utf_types v1.0.0
    Checking fnv v1.0.7
    Checking hashbrown v0.16.1
    Checking allocator-api2 v0.2.22
    Checking gimli v0.33.0
    Checking bumpalo v3.20.4
    Checking utf8_iter v1.1.0
    Checking icu_locale_core v2.4.0
    Checking digest v0.10.7
    Checking cranelift-bforest v0.138.0
    Checking postcard v1.2.0
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking cpufeatures v0.2.17
    Checking rustc-hash v2.1.3
    Checking arbitrary v1.5.0
   Compiling find-msvc-tools v0.1.16
   Compiling libc v0.2.191
   Compiling serde_json v1.0.154
   Compiling shlex v2.0.1
   Compiling cc v1.12.0
    Checking cranelift-control v0.138.0
    Checking regalloc2 v0.15.3
    Checking sha2 v0.10.9
    Checking icu_provider v2.4.0
    Checking icu_collections v2.4.0
    Checking winapi-util v0.1.11
    Checking semver v1.0.28
    Checking bitflags v2.13.2
    Checking wasmparser v0.263.0
    Checking termcolor v1.4.1
   Compiling wasmtime v51.0.0
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
    Checking icu_normalizer v2.4.0
    Checking wasmprinter v0.263.0
    Checking icu_properties v2.4.0
    Checking object v0.40.0
   Compiling async-trait v0.1.92
    Checking either v1.19.0
    Checking wasmtime-internal-component-util v51.0.0
    Checking apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
    Checking wasmtime-environ v51.0.0
    Checking idna_adapter v1.2.2
    Checking apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking idna v1.1.0
    Checking cranelift-frontend v0.138.0
    Checking cranelift-native v0.138.0
    Checking itertools v0.14.0
    Checking itoa v1.0.19
    Checking url v2.5.8
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking once_cell v1.21.4
    Checking base64 v0.22.1
    Checking mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
    Checking apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
    Checking public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
    Checking apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
    Checking apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Checking cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
    Checking http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
    Checking fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
    Checking apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2m 48s
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 101
seconds: 433
```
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

error: 1 target failed:
    `-p apiclient-engine --test engine_process_ends`
```
reasons:
```
127-stand-in output
128-@PROCESS {"role":"engine","zone_pid":5628,"pids":[7992]}
129-stand-in output
130:@E {"phase":"assert","cond":"panic","at":"engine\\..\\..\\testing\\native\\engine_process_ends.rs:205","reason":"assertion `left == right` failed: \n  left: Code(101)\n right: Terminated(-1073740791)"}
131:error: test failed, to rerun pass `-p apiclient-engine --test engine_process_ends`
132-     Running unittests src\main.rs (target\host-dev\deps\apiclient_host-631e3b3afec1f7bf.exe)
133-
134-running 0 tests
135-
136-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
137-
138-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-97ecb690e772114c.exe)
139-
140-running 2 tests
141-test protocol::tests::refusals ... ok
142-test protocol::tests::round_trips ... ok
143-
144-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
145-
146-     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-18c8b1b1c84d9e95.exe)
147-@PROCESS {"role":"network","zone_pid":7864,"pids":[5456]}
148-@PROCESS {"role":"network","zone_pid":7864,"pids":[7520]}
149-net_process_ends: every row holds
150-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-63737813799d0434.exe)
151-
152-running 3 tests
153-test frame::tests::an_oversized_length_is_refused_before_its_payload ... ok
154-test frame::tests::a_stream_ending_inside_a_frame_is_refused ... ok
155-test frame::tests::frames_split_anywhere_arrive_whole_and_in_order ... ok
156-
--
275-
276-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
277-
278:error: 1 target failed:
279-    `-p apiclient-engine --test engine_process_ends`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 0
seconds: 8
```
   Compiling windows-link v0.2.1
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling windows-sys v0.61.2
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 6.20s
     Running `target\host-dev\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
engine role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("5", Code(0))	0	holds
win32k lockdown: user32.dll does not load	("1114", Code(0))	0	holds
```

red steps: 1
