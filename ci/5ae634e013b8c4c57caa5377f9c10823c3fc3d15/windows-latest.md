# host matrix
runner: Windows X64 (win25-vs2026 20261129.326.1)
revision: 5ae634e013b8c4c57caa5377f9c10823c3fc3d15
run: https://github.com/NDevTK/APIClient/actions/runs/47582842886 attempt 1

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
seconds: 136
```
    Checking postcard v1.2.0
   Compiling libc v0.2.191
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking arbitrary v1.5.0
   Compiling zmij v1.0.23
   Compiling find-msvc-tools v0.1.16
    Checking rustc-hash v2.1.3
   Compiling shlex v2.0.1
    Checking regalloc2 v0.15.3
    Checking cranelift-control v0.138.0
   Compiling cc v1.12.0
    Checking tinystr v0.8.5
    Checking winapi-util v0.1.11
    Checking semver v1.0.28
    Checking writeable v0.6.4
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
    Checking litemap v0.8.3
    Checking utf_types v1.0.0
    Checking icu_locale_core v2.4.0
    Checking utf8_iter v1.1.0
    Checking wasmparser v0.263.0
   Compiling wasmtime v51.0.0
    Checking termcolor v1.4.1
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
   Compiling serde_json v1.0.154
    Checking leb128fmt v0.1.0
   Compiling cfg_aliases v0.2.2
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
    Checking wasmprinter v0.263.0
   Compiling winit v0.30.12
    Checking wasm-encoder v0.263.0
    Checking object v0.40.0
    Checking icu_provider v2.4.0
    Checking icu_collections v2.4.0
   Compiling async-trait v0.1.92
    Checking either v1.19.0
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Checking wasmtime-internal-component-util v51.0.0
    Checking wasmtime-environ v51.0.0
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling ref-cast v1.0.27
    Checking icu_normalizer v2.4.0
    Checking icu_properties v2.4.0
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
    Checking pin-project-lite v0.2.18
    Checking tracing-core v0.1.36
    Checking tracing v0.1.44
    Checking windows-targets v0.52.6
    Checking rayon v1.12.0
    Checking idna_adapter v1.2.2
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking percent-encoding v2.3.2
    Checking once_cell v1.21.4
    Checking raw-window-handle v0.6.2
    Checking form_urlencoded v1.2.3
    Checking idna v1.1.0
    Checking windows-sys v0.52.0
    Checking smol_str v0.2.2
    Checking dpi v0.1.2
    Checking itoa v1.0.19
    Checking unicode-segmentation v1.13.3
    Checking cursor-icon v1.2.0
    Checking url v2.5.8
    Checking softbuffer v0.4.8
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
    Checking base64 v0.22.1
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2m 14s
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 101
seconds: 579
```
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_compositor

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

   Doc-tests apiclient_view

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests apiclient_window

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

error: 3 targets failed:
    `-p apiclient-host --bin apiclient-host`
    `-p apiclient-host --test engine_role`
    `-p apiclient-zone --lib`
```
ran:
```
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_check-95c5cbe2ead407b2.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_compositor-d276bc5c39dc71f6.exe)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_engine-e59b221e334a8ed3.exe)
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-3b649e0d6d77392a.exe)
engine_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_host-de7a9274598efef3.exe)
test result: FAILED. 28 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running tests\engine_role.rs (target\host-dev\deps\engine_role-d59cf7e54670828d.exe)
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-c9e06f26cfef1297.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-e730adaf0472d64a.exe)
net_process_ends: every row holds
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-091811b3dd21d54c.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-a9cbfc371d21dac5.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-6fe543fc63ff381e.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_zone-505254307906b17b.exe)
test result: FAILED. 29 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
     Running unittests src\lib.rs (target\host-dev\deps\cookie_jar-f9b27d94760776f5.exe)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\fetch_metadata-c099f147c41813ab.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\http_cache-3445d2936a7ad539.exe)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\mime_sniff-e1851acf67f76aee.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\public_suffix-6aa1f5e8561886a1.exe)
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
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```
reasons:
```
196-test notice::tests::open_record ... ok
197-test notice::tests::provision_record ... ok
198-test operations::tests::records_are_read_as_input ... ok
199:test notice::tests::tables_are_the_headers ... FAILED
200-test registry::tests::openers ... ok
201-test registry::tests::keys_and_askers ... ok
202-test registry::tests::origin_agent_cluster ... ok
203-test requests::tests::document_fetch_grammar ... ok
204-test requests::tests::held_responses ... ok
205-test session::tests::auxiliaries ... ok
206-test session::tests::opener_claims ... ok
207-test session::tests::records ... ok
208-test web_test::tests::observed_report_lines_only ... ok
209-test park_store::tests::residues_round_trip_and_are_bounded ... ok
210-
211:failures:
212-
213----- notice::tests::tables_are_the_headers stdout ----
214-
215:thread 'notice::tests::tables_are_the_headers' (4508) panicked at src\notice.rs:748:46:
216-the list ends at a blank line
217-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
218-
219-
220:failures:
221-    notice::tests::tables_are_the_headers
222-
223:test result: FAILED. 28 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
224-
225:error: test failed, to rerun pass `-p apiclient-host --bin apiclient-host`
226-     Running tests\engine_role.rs (target\host-dev\deps\engine_role-d59cf7e54670828d.exe)
227-
228-running 1 test
229:test the_engine_role_starts_seals_and_ends ... FAILED
230-
231:failures:
232-
233----- the_engine_role_starts_seals_and_ends stdout ----
234-
235:thread 'the_engine_role_starts_seals_and_ends' (6928) panicked at tests\engine_role.rs:16:5:
236-the engine role's self-test failed (ExitStatus(ExitStatus(1))): sandbox selftest: the engine process closed its channel (the engine process ended: Terminated(-1073741502))
237-
238-note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
239-
240-
241:failures:
242-    the_engine_role_starts_seals_and_ends
243-
244:test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
245-
246:error: test failed, to rerun pass `-p apiclient-host --test engine_role`
247-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-c9e06f26cfef1297.exe)
248-
249-running 2 tests
250-test protocol::tests::refusals ... ok
251-test protocol::tests::round_trips ... ok
252-
253-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
254-
255-     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-e730adaf0472d64a.exe)
256-@PROCESS {"role":"network","zone_pid":1632,"pids":[6336]}
257-@PROCESS {"role":"network","zone_pid":1632,"pids":[7604]}
258-@PROCESS {"role":"network","zone_pid":1632,"pids":[10096]}
259-net_process_ends: every row holds
260-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-091811b3dd21d54c.exe)
261-
262-running 4 tests
263-test frame::tests::frames_split_anywhere_arrive_whole_and_in_order ... ok
264-test frame::tests::an_oversized_length_is_refused_before_its_payload ... ok
265-test frame::tests::the_stream_is_handed_out_drained ... ok
266-test frame::tests::a_stream_ending_inside_a_frame_is_refused ... ok
267-
268-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
269-
270-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-a9cbfc371d21dac5.exe)
271-
--
297-test pending::tests::a_line_and_its_refusals ... ok
298-test pending::tests::content ... ok
299-test record_store::tests::another_partitions_file_is_refused - should panic ... ok
300:test record_store::tests::a_torn_last_line_is_cut_off ... FAILED
301-test record_store::tests::entry_spelling_is_the_header ... ok
302-test record_store::tests::finding_spelling_is_the_header ... ok
303-test record_store::tests::counts_add_once_per_rise ... ok
304-test record_store::tests::entries_fill_the_entry_rows ... ok
305-test record_store::tests::findings_fill_the_findings_rows ... ok
306-test record_store::tests::gaps_sum_their_reporters ... ok
307-test record_store::tests::solver_match_joins_concrete_rows ... ok
308-test record_store::tests::records_fill_the_api_rows ... ok
309-test record_store::tests::identities_reach_the_partition_only ... ok
310-test record_store::tests::take_spelling_is_the_header ... ok
311-test record_store::tests::spellings_are_disjoint ... ok
312-test record_store::tests::statements_outside_the_grammar_are_refused ... ok
313-test request_referrer::tests::origin_header ... ok
314-test request_referrer::tests::referrer_by_policy ... ok
315-test xhr_send::tests::grammar ... ok
316-test record_store::tests::the_profile_size_spans_unread_partitions ... ok
317-test record_store::tests::the_product_outlives_the_session ... ok
318-test record_store::tests::a_file_is_bounded_by_its_identities ... ok
319-
320:failures:
321-
322----- record_store::tests::a_torn_last_line_is_cut_off stdout ----
323-
324:thread 'record_store::tests::a_torn_last_line_is_cut_off' (6988) panicked at zone\src\record_store.rs:757:33:
325-C:\Users\RUNNER~1\AppData\Local\Temp\apiclient-record-store-2480-torn\65c74c15a686187bb6bbf9958f494fc6.set's torn last line cannot be cut: Access is denied. (os error 5)
326-
327-
328:failures:
329-    record_store::tests::a_torn_last_line_is_cut_off
330-
331:test result: FAILED. 29 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
332-
333:error: test failed, to rerun pass `-p apiclient-zone --lib`
334-     Running unittests src\lib.rs (target\host-dev\deps\cookie_jar-f9b27d94760776f5.exe)
335-
336-running 3 tests
337-test parse::tests::dates ... ok
338-test view_tests::document_view_round_trips ... ok
339-test chrome_rows::chrome_155_rows ... ok
340-
341-test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
342-
343-     Running unittests src\lib.rs (target\host-dev\deps\fetch_metadata-c099f147c41813ab.exe)
344-
345-running 2 tests
346-test chrome_rows::chrome_155_rows ... ok
347-test chrome_rows::controls ... ok
348-
349-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
350-
351-     Running unittests src\lib.rs (target\host-dev\deps\http_cache-3445d2936a7ad539.exe)
352-
353-running 10 tests
354-test date::tests::three_forms ... ok
355-test fields::tests::coalescing ... ok
356-test freshness::tests::chromium_lifetimes ... ok
357-test tests::fresh_is_answered_and_stale_is_validated ... ok
358-test tests::invalidation_dooms_the_writer ... ok
--
458-
459-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
460-
461:error: 3 targets failed:
462-    `-p apiclient-host --bin apiclient-host`
463-    `-p apiclient-host --test engine_role`
464-    `-p apiclient-zone --lib`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 1
seconds: 12
```
   Compiling windows-sys v0.61.2
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 6.52s
     Running `target\host-dev\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
engine role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("5", Code(0))	0	holds
lockdown token: a file Users may read	("5", Code(0))	("5", Code(0))	REFUSED
win32k lockdown: user32.dll does not load	("1114", Code(0))	("1114", Code(0))	REFUSED
alternate desktop	("user32 load failed: A dynamic link library (DLL) initialization routine failed. (os error 1114)|user32 load failed: Not enough memory resources are available to process this command. (os error 8)", Code(0))	"Default"	REFUSED
AppContainer: a file granted to the network role's package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5 hosts=0", Code(0))	"ac=0 granted=0 ungranted=0 packages=0 hosts=0"	holds
low-privilege AppContainer: a file granted to every app package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5 hosts=0", Code(0))	"ac=0 granted=0 ungranted=0 packages=0 hosts=0"	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```
ran:
```
     Running `target\host-dev\examples\sandbox_probe.exe`
```
reasons:
```
13-AppContainer: a file granted to the network role's package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5 hosts=0", Code(0))	"ac=0 granted=0 ungranted=0 packages=0 hosts=0"	holds
14-low-privilege AppContainer: a file granted to every app package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5 hosts=0", Code(0))	"ac=0 granted=0 ungranted=0 packages=0 hosts=0"	holds
15-pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
16:error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```

red steps: 2
