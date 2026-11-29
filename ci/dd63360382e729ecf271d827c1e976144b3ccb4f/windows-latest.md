# host matrix
runner: Windows X64 (win25-vs2026 20261123.321.1)
revision: dd63360382e729ecf271d827c1e976144b3ccb4f
run: https://github.com/NDevTK/APIClient/actions/runs/46216098957 attempt 1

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
seconds: 2
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --exclude apiclient-net-process --all-targets -- -D warnings
exit: 0
seconds: 245
```
    Checking crypto-common v0.1.7
    Checking block-buffer v0.10.4
    Checking cranelift-entity v0.138.0
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
    Checking memchr v2.8.3
    Checking allocator-api2 v0.2.22
    Checking fnv v1.0.7
    Checking hashbrown v0.16.1
    Checking gimli v0.33.0
    Checking bumpalo v3.20.4
    Checking cranelift-bforest v0.138.0
    Checking digest v0.10.7
    Checking postcard v1.2.0
    Checking tinystr v0.8.5
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling shlex v2.0.1
    Checking cpufeatures v0.2.17
   Compiling find-msvc-tools v0.1.16
   Compiling serde_json v1.0.154
    Checking arbitrary v1.5.0
    Checking rustc-hash v2.1.3
    Checking litemap v0.8.3
    Checking writeable v0.6.4
    Checking utf_types v1.0.0
   Compiling libc v0.2.191
    Checking utf8_iter v1.1.0
    Checking icu_locale_core v2.4.0
    Checking cranelift-control v0.138.0
    Checking regalloc2 v0.15.3
   Compiling cc v1.12.0
    Checking sha2 v0.10.9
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
    Checking either v1.19.0
    Checking apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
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
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 4m 04s
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 101
seconds: 968
```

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

error: 2 targets failed:
    `-p apiclient-engine --test engine_process_ends`
    `-p apiclient-net --test net_process_ends`
```
reasons:
```
126-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
127-
128-     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-3b955d6dcb845f60.exe)
129:@E {"phase":"assert","cond":"panic","at":"engine\\..\\..\\testing\\native\\engine_process_ends.rs:192","reason":"assertion `left == right` failed\n  left: Err(EngineFailure(\"the engine process closed its channel (the engine process ended: Terminated(-1073741515))\"))\n right: Ok(7)"}
130:error: test failed, to rerun pass `-p apiclient-engine --test engine_process_ends`
131-     Running unittests src\main.rs (target\host-dev\deps\apiclient_host-61af189ac89543cb.exe)
132-
133-running 2 tests
134-test registry::tests::origin_agent_cluster ... ok
135-test registry::tests::keys_and_askers ... ok
136-
137-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
138-
139-     Running tests\engine_role.rs (target\host-dev\deps\engine_role-f7f79f8a88e6610b.exe)
140-
141-running 1 test
142-test the_engine_role_starts_seals_and_ends ... ok
143-
144-test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
145-
146-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-3556ffc71323551b.exe)
147-
148-running 2 tests
149-test protocol::tests::refusals ... ok
150-test protocol::tests::round_trips ... ok
151-
152-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
153-
154-     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-f274f69c4c3eebdb.exe)
155:@E {"phase":"assert","cond":"panic","at":"net\\src\\lib.rs:252","reason":"the network process did not acknowledge a test endpoint: Err(Network(\"the network process ended (the network process ended: Terminated(-1073741515))\"))"}
156:error: test failed, to rerun pass `-p apiclient-net --test net_process_ends`
157-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-68337b971a9a14f2.exe)
158-
159-running 3 tests
160-test frame::tests::an_oversized_length_is_refused_before_its_payload ... ok
161-test frame::tests::a_stream_ending_inside_a_frame_is_refused ... ok
162-test frame::tests::frames_split_anywhere_arrive_whole_and_in_order ... ok
163-
164-test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
165-
166-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_zone-ed5afea893524d4f.exe)
167-
168-running 6 tests
169-test chrome_request::tests::measured_preflight_order ... ok
170-test chrome_request::tests::measured_orders ... ok
171-test cors::tests::check ... ok
172-test cors_preflight::tests::judgement_and_cache ... ok
173-test pending::tests::a_line_and_its_refusals ... ok
174-test pending::tests::content ... ok
175-
176-test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
177-
178-     Running unittests src\lib.rs (target\host-dev\deps\cookie_jar-7e837fe6f6dd7aaa.exe)
179-
180-running 3 tests
181-test parse::tests::dates ... ok
--
282-
283-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
284-
285:error: 2 targets failed:
286-    `-p apiclient-engine --test engine_process_ends`
287-    `-p apiclient-net --test net_process_ends`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 1
seconds: 7
```
   Compiling windows-sys v0.61.2
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 7.06s
     Running `target\host-dev\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Terminated(-1073741515))]	[Closed, Ended(Terminated(-1073741515))]	REFUSED
pump: a silent peer holds no other peer	([Closed, Ended(Terminated(-1073741515))], Killed)	[Closed, Ended(Terminated(-1073741515))]	REFUSED
engine role sealed: exec	Terminated(-1073741515)	Code(0)	REFUSED
network role sealed: exec	Terminated(-1073741515)	Terminated(-1073741515)	REFUSED
restricted token: a file only the user may read	("", Terminated(-1073741515))	0	REFUSED
lockdown token: a file Users may read	("", Terminated(-1073741515))	("0", Code(0))	REFUSED
win32k lockdown: user32.dll does not load	("", Terminated(-1073741515))	0	REFUSED
alternate desktop	("user32 load failed: A dynamic link library (DLL) initialization routine failed. (os error 1114)", Code(0))	"Default"	REFUSED
error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```
reasons:
```
10-lockdown token: a file Users may read	("", Terminated(-1073741515))	("0", Code(0))	REFUSED
11-win32k lockdown: user32.dll does not load	("", Terminated(-1073741515))	0	REFUSED
12-alternate desktop	("user32 load failed: A dynamic link library (DLL) initialization routine failed. (os error 1114)", Code(0))	"Default"	REFUSED
13:error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```

red steps: 2
