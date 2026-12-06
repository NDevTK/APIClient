# host matrix
runner: Windows X64 (win25-vs2026 20261129.326.1)
revision: 8c661b46c9c221cf772e7438948c85a696f8ff94
run: https://github.com/NDevTK/APIClient/actions/runs/47586399060 attempt 1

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

## curl-impersonate
command: node ../engine/curl_impersonate.mjs
exit: 1
seconds: 42
```
[curl-impersonate] building a3607f92732444d33692ce6330fe0a7e from 050900aaeb01946c27362033f9b65033a7e03499 in C:\o\curl-impersonate-work-a3607f92732444d33692ce6330fe0a7e.9168
[curl-impersonate] ZLIB      sha256 02dd159783677a749c04adbdd02b55b8a2bcc7e054f51b76b549199a916ad584  https://github.com/madler/zlib/releases/download/v1.4/zlib-1.4.tar.gz
[curl-impersonate] ZSTD      sha256 2ba599ae2a257976278e7e71e998433a387bfd18aa7b78678229fd5d84f5e9b8  https://github.com/facebook/zstd/releases/download/v1.6.0/zstd-1.6.0.tar.gz
[curl-impersonate] BROTLI    sha256 98d35d11a78dc453aebb7d10c3748f3f73ff78c8267c0dc697b8631f67bf7e8f  https://github.com/google/brotli/archive/refs/tags/v1.2.1.tar.gz
[curl-impersonate] BORINGSSL sha256 347252dad6dc613ecb62d4d72f47d21d3f64ad9a2bbf5770f18de7a0e60e5361  https://github.com/google/boringssl/archive/156c7b75ae9b8c3b3f847acf264f17594c3859fb.zip
[curl-impersonate] NGHTTP2   sha256 607b174554d22a828bc532d1d734fe0f729b5d5ed207f2f12e96a62e83f29c55  https://github.com/nghttp2/nghttp2/releases/download/v1.63.0/nghttp2-1.63.0.tar.bz2
[curl-impersonate] NGTCP2    sha256 871ec97ad86803cf312901b0c393b0ee70163e25a87c9b2894d1234341ce4e97  https://github.com/ngtcp2/ngtcp2/releases/download/v1.20.0/ngtcp2-1.20.0.tar.bz2
[curl-impersonate] NGHTTP3   sha256 c6c491a52804814098e446630e6efc459afc0d3da7952ffe6cbdc0b3f99b2b62  https://github.com/ngtcp2/nghttp3/releases/download/v1.15.0/nghttp3-1.15.0.tar.bz2
[curl-impersonate] CARES     sha256 9364b70a12eb59a06830fb488d9357f90100dff0d98b23ea3593a183d43e6f2f  https://github.com/c-ares/c-ares/releases/download/v1.34.9/c-ares-1.34.9.tar.gz
[curl-impersonate] CURL      sha256 d0605d5883124ef5ae64c6d2b307e1417c482b362583b57491fdf37d9a99a792  https://github.com/curl/curl/archive/curl-8_23_0.tar.gz
-- The C compiler identification is Clang 20.1.8 with MSVC-like command-line
-- The CXX compiler identification is Clang 20.1.8 with MSVC-like command-line
-- Detecting C compiler ABI info
-- Detecting C compiler ABI info - done
-- Check for working C compiler: C:/Program Files/LLVM/bin/clang-cl.exe - skipped
-- Detecting C compile features
-- Detecting C compile features - done
-- Detecting CXX compiler ABI info
-- Detecting CXX compiler ABI info - done
-- Check for working CXX compiler: C:/Program Files/LLVM/bin/clang-cl.exe - skipped
-- Detecting CXX compile features
-- Detecting CXX compile features - done
-- curl-impersonate version: 050900aae
-- Configuring incomplete, errors occurred!
file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:36
    throw new Error("[curl-impersonate] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") +
          ^

Error: [curl-impersonate] cmake configure failed (rc=1)
CMake Error at CMakeLists.txt:80 (set):
  Syntax error in cmake code at

    C:/o/curl-impersonate-work-a3607f92732444d33692ce6330fe0a7e.9168/src/CMakeLists.txt:80

  when parsing string

    C:\o\curl-impersonate-work-a3607f92732444d33692ce6330fe0a7e.9168\dl\zlib-1.4.tar.gz

  Invalid character escape '\o'.



    at must (file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:36:11)
    at curlImpersonate (file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:219:3)
    at file:///D:/a/APIClient/APIClient/engine/curl_impersonate.mjs:252:13
    at ModuleJob.run (node:internal/modules/esm/module_job:343:25)
    at async onImport.tracePromise.__proto__ (node:internal/modules/esm/loader:681:26)
    at async asyncRunEntryPointWithESMLoader (node:internal/modules/run_main:117:5)

Node.js v22.23.5
```
reasons:
```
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
seconds: 128
```
    Checking postcard v1.2.0
   Compiling find-msvc-tools v0.1.16
   Compiling zmij v1.0.23
    Checking rustc-hash v2.1.3
   Compiling libc v0.2.191
   Compiling shlex v2.0.1
    Checking arbitrary v1.5.0
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling cc v1.12.0
    Checking regalloc2 v0.15.3
    Checking cranelift-control v0.138.0
    Checking tinystr v0.8.5
    Checking winapi-util v0.1.11
    Checking semver v1.0.28
    Checking utf_types v1.0.0
    Checking litemap v0.8.3
    Checking writeable v0.6.4
   Compiling apiclient-view v0.0.0 (D:\a\APIClient\APIClient\host\view)
   Compiling mime_sniff v0.0.0 (D:\a\APIClient\APIClient\host\modules\mime_sniff)
    Checking icu_locale_core v2.4.0
    Checking utf8_iter v1.1.0
    Checking wasmparser v0.263.0
   Compiling wasmtime v51.0.0
    Checking termcolor v1.4.1
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
    Checking leb128fmt v0.1.0
   Compiling cfg_aliases v0.2.2
   Compiling public_suffix v0.0.0 (D:\a\APIClient\APIClient\host\modules\public_suffix)
   Compiling serde_json v1.0.154
   Compiling winit v0.30.12
    Checking wasmprinter v0.263.0
    Checking wasm-encoder v0.263.0
    Checking object v0.40.0
    Checking icu_provider v2.4.0
    Checking icu_collections v2.4.0
   Compiling async-trait v0.1.92
    Checking wasmtime-internal-component-util v51.0.0
   Compiling apiclient-net v0.0.0 (D:\a\APIClient\APIClient\host\net)
    Checking either v1.19.0
    Checking wasmtime-environ v51.0.0
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling ref-cast v1.0.27
   Compiling apiclient-zone v0.0.0 (D:\a\APIClient\APIClient\host\zone)
    Checking icu_properties v2.4.0
    Checking icu_normalizer v2.4.0
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
    Checking tracing-core v0.1.36
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
    Checking pin-project-lite v0.2.18
   Compiling http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
   Compiling fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
   Compiling cookie_jar v0.0.0 (D:\a\APIClient\APIClient\host\modules\cookie_jar)
   Compiling apiclient-compositor v0.0.0 (D:\a\APIClient\APIClient\host\compositor)
    Checking tracing v0.1.44
    Checking windows-targets v0.52.6
    Checking rayon v1.12.0
    Checking idna_adapter v1.2.2
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking once_cell v1.21.4
    Checking raw-window-handle v0.6.2
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking idna v1.1.0
    Checking windows-sys v0.52.0
    Checking dpi v0.1.2
    Checking smol_str v0.2.2
    Checking unicode-segmentation v1.13.3
    Checking itoa v1.0.19
    Checking cursor-icon v1.2.0
    Checking url v2.5.8
    Checking softbuffer v0.4.8
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
    Checking base64 v0.22.1
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2m 06s
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 101
seconds: 537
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
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_check-bb44634b8cc36ea9.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_compositor-699b972bd1c8ab72.exe)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_engine-c6c73deb133cbe0b.exe)
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.22s
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-d30755d220dfc644.exe)
engine_process_ends: every row holds
     Running unittests src\main.rs (target\host-dev\deps\apiclient_host-f688c3a8d6036ba3.exe)
test result: FAILED. 28 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running tests\engine_role.rs (target\host-dev\deps\engine_role-5be621244a0cc884.exe)
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-d3916ecffc3ba62c.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-5c4d225c8b8a7000.exe)
net_process_ends: every row holds
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-7d7a545071f435ac.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-f3490d025f92f6c3.exe)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_window-d2f230631294e787.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_zone-6f8a573a5cf57cec.exe)
test result: FAILED. 29 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
     Running unittests src\lib.rs (target\host-dev\deps\cookie_jar-e93e2dba79c44bf6.exe)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\fetch_metadata-73c7b77d5425748f.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\http_cache-87cc355157a28cfb.exe)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\mime_sniff-296579ef3269a9fb.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running unittests src\lib.rs (target\host-dev\deps\public_suffix-4398f1a53d595816.exe)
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
215:thread 'notice::tests::tables_are_the_headers' (9268) panicked at src\notice.rs:748:46:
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
226-     Running tests\engine_role.rs (target\host-dev\deps\engine_role-5be621244a0cc884.exe)
227-
228-running 1 test
229:test the_engine_role_starts_seals_and_ends ... FAILED
230-
231:failures:
232-
233----- the_engine_role_starts_seals_and_ends stdout ----
234-
235:thread 'the_engine_role_starts_seals_and_ends' (4588) panicked at tests\engine_role.rs:16:5:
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
247-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_net-d3916ecffc3ba62c.exe)
248-
249-running 2 tests
250-test protocol::tests::refusals ... ok
251-test protocol::tests::round_trips ... ok
252-
253-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
254-
255-     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-5c4d225c8b8a7000.exe)
256-@PROCESS {"role":"network","zone_pid":1176,"pids":[9420]}
257-@PROCESS {"role":"network","zone_pid":1176,"pids":[8236]}
258-@PROCESS {"role":"network","zone_pid":1176,"pids":[1440]}
259-net_process_ends: every row holds
260-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-7d7a545071f435ac.exe)
261-
262-running 4 tests
263-test frame::tests::frames_split_anywhere_arrive_whole_and_in_order ... ok
264-test frame::tests::an_oversized_length_is_refused_before_its_payload ... ok
265-test frame::tests::the_stream_is_handed_out_drained ... ok
266-test frame::tests::a_stream_ending_inside_a_frame_is_refused ... ok
267-
268-test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
269-
270-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_view-f3490d025f92f6c3.exe)
271-
--
297-test pending::tests::a_line_and_its_refusals ... ok
298-test pending::tests::content ... ok
299-test record_store::tests::another_partitions_file_is_refused - should panic ... ok
300:test record_store::tests::a_torn_last_line_is_cut_off ... FAILED
301-test record_store::tests::entry_spelling_is_the_header ... ok
302-test record_store::tests::counts_add_once_per_rise ... ok
303-test record_store::tests::finding_spelling_is_the_header ... ok
304-test record_store::tests::entries_fill_the_entry_rows ... ok
305-test record_store::tests::gaps_sum_their_reporters ... ok
306-test record_store::tests::findings_fill_the_findings_rows ... ok
307-test record_store::tests::identities_reach_the_partition_only ... ok
308-test record_store::tests::solver_match_joins_concrete_rows ... ok
309-test record_store::tests::records_fill_the_api_rows ... ok
310-test record_store::tests::take_spelling_is_the_header ... ok
311-test record_store::tests::statements_outside_the_grammar_are_refused ... ok
312-test record_store::tests::the_product_outlives_the_session ... ok
313-test record_store::tests::spellings_are_disjoint ... ok
314-test request_referrer::tests::origin_header ... ok
315-test request_referrer::tests::referrer_by_policy ... ok
316-test xhr_send::tests::grammar ... ok
317-test record_store::tests::the_profile_size_spans_unread_partitions ... ok
318-test record_store::tests::a_file_is_bounded_by_its_identities ... ok
319-
320:failures:
321-
322----- record_store::tests::a_torn_last_line_is_cut_off stdout ----
323-
324:thread 'record_store::tests::a_torn_last_line_is_cut_off' (9444) panicked at zone\src\record_store.rs:757:33:
325-C:\Users\RUNNER~1\AppData\Local\Temp\apiclient-record-store-7868-torn\65c74c15a686187bb6bbf9958f494fc6.set's torn last line cannot be cut: Access is denied. (os error 5)
326-
327-
328:failures:
329-    record_store::tests::a_torn_last_line_is_cut_off
330-
331:test result: FAILED. 29 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
332-
333:error: test failed, to rerun pass `-p apiclient-zone --lib`
334-     Running unittests src\lib.rs (target\host-dev\deps\cookie_jar-e93e2dba79c44bf6.exe)
335-
336-running 3 tests
337-test parse::tests::dates ... ok
338-test view_tests::document_view_round_trips ... ok
339-test chrome_rows::chrome_155_rows ... ok
340-
341-test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
342-
343-     Running unittests src\lib.rs (target\host-dev\deps\fetch_metadata-73c7b77d5425748f.exe)
344-
345-running 2 tests
346-test chrome_rows::chrome_155_rows ... ok
347-test chrome_rows::controls ... ok
348-
349-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
350-
351-     Running unittests src\lib.rs (target\host-dev\deps\http_cache-87cc355157a28cfb.exe)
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
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 6.94s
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

red steps: 3
