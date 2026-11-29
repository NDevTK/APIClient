# host matrix
runner: Windows X64 (win25-vs2026 20261123.321.1)
revision: ea48206cac0f85154962818bdf46c6cededa12a3
run: https://github.com/NDevTK/APIClient/actions/runs/46236578235 attempt 1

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
exit: 1
seconds: 1
```
     WorldGone(Vec<u8>),
     /// qjs_perform: a cross-agent operation another instance asked of a document of this one, verbatim
     /// (remote_op.h's record), under the zone's rendezvous token.
[31m-    Perform { token: Vec<u8>, record: Vec<u8> },
[0m[32m+    Perform {
[0m[32m+        token: Vec<u8>,
[0m[32m+        record: Vec<u8>,
[0m[32m+    },
[0m     /// qjs_host_answer_remote: a completion a peer's timeline `world` (with its marks) produced for this
     /// instance's rendezvous `req`, in remote_object.c's grammar; answered by whether a flow took it.
     HostAnswerRemote {
Diff in \\?\D:\a\APIClient\APIClient\host\src\operations.rs:117:
 
     #[test]
     fn records_are_read_as_input() {
[31m-        let ok = parse("windowproxy.get\td2\td1:0:3\tderived,undriven,unpinned\t-\tlength").unwrap();
[0m[32m+        let ok =
[0m[32m+            parse("windowproxy.get\td2\td1:0:3\tderived,undriven,unpinned\t-\tlength").unwrap();
[0m         assert_eq!((ok.verb, ok.target), ("windowproxy.get", "d2"));
         assert_eq!(ok.marks, "derived,undriven,unpinned");
         assert!(
Diff in \\?\D:\a\APIClient\APIClient\host\src\session.rs:77:
     },
     WorldGone(String),
     /// A cross-agent operation the zone hands this instance to perform (qjs_perform).
[31m-    Perform { token: String, record: String },
[0m[32m+    Perform {
[0m[32m+        token: String,
[0m[32m+        record: String,
[0m[32m+    },
[0m     /// A peer timeline's completion for this instance's rendezvous `req` (qjs_host_answer_remote).
     Answer {
         req: u32,
Diff in \\?\D:\a\APIClient\APIClient\host\src\session.rs:421:
                         .qjs_route(record.as_bytes(), stamp.as_bytes(), due)?
                 }
                 Delivery::WorldGone(world) => me.process.qjs_world_gone(world.as_bytes())?,
[31m-                Delivery::Perform { token, record } => {
[0m[31m-                    me.process.qjs_perform(token.as_bytes(), record.as_bytes())?
[0m[31m-                }
[0m[32m+                Delivery::Perform { token, record } => me
[0m[32m+                    .process
[0m[32m+                    .qjs_perform(token.as_bytes(), record.as_bytes())?,
[0m                 Delivery::Answer {
                     req,
                     world,
Diff in \\?\D:\a\APIClient\APIClient\host\src\session.rs:596:
                 let from = self.instances[i].id;
                 refuse_unless(
                     self.operations.of(&token, from).is_some(),
[31m-                    format!("a remoteop.exhausted names the token {token}, which this zone did not hand this instance"),
[0m[32m+                    format!(
[0m[32m+                        "a remoteop.exhausted names the token {token}, which this zone did not hand this instance"
[0m[32m+                    ),
[0m                 )?;
[31m-                let h = self.operations.take(&token).expect("the token was just found");
[0m[32m+                let h = self
[0m[32m+                    .operations
[0m[32m+                    .take(&token)
[0m[32m+                    .expect("the token was just found");
[0m                 self.deliver(h.asker, Delivery::Exhausted(h.req));
                 Ok(())
             }
Diff in \\?\D:\a\APIClient\APIClient\host\src\session.rs:608:
                 let from = self.instances[i].id;
                 refuse_unless(
                     self.operations.of(&token, from).is_some(),
[31m-                    format!("a remoteop.retracted names the token {token}, which this zone did not hand this instance"),
[0m[32m+                    format!(
[0m[32m+                        "a remoteop.retracted names the token {token}, which this zone did not hand this instance"
[0m[32m+                    ),
[0m                 )?;
[31m-                let h = self.operations.take(&token).expect("the token was just found");
[0m[32m+                let h = self
[0m[32m+                    .operations
[0m[32m+                    .take(&token)
[0m[32m+                    .expect("the token was just found");
[0m                 let a = self.index_of(h.asker);
                 if self.instances[a].state == State::Done {
                     return Ok(());
```
reasons:
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --exclude apiclient-net-process --all-targets -- -D warnings
exit: 101
seconds: 254
```
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling shlex v2.0.1
    Checking rustc-hash v2.1.3
    Checking writeable v0.6.4
   Compiling find-msvc-tools v0.1.16
   Compiling serde_json v1.0.154
    Checking arbitrary v1.5.0
    Checking utf_types v1.0.0
   Compiling libc v0.2.191
    Checking utf8_iter v1.1.0
    Checking cranelift-control v0.138.0
   Compiling cc v1.12.0
    Checking icu_locale_core v2.4.0
    Checking regalloc2 v0.15.3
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
    Checking http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
    Checking fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
    Checking apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
error: field `0` is never read
  --> src\session.rs:58:12
   |
58 |     Native(PathBuf),
   |     ------ ^^^^^^^
   |     |
   |     field in this variant
   |
   = note: `-D dead-code` implied by `-D warnings`
   = help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`
help: consider changing the field to be of unit type to suppress this warning while preserving the field numbering, or remove the field
   |
58 -     Native(PathBuf),
58 +     Native(()),
   |

error: could not compile `apiclient-host` (bin "apiclient-host" test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
273-    Checking http_cache v0.0.0 (D:\a\APIClient\APIClient\host\modules\http_cache)
274-    Checking fetch_metadata v0.0.0 (D:\a\APIClient\APIClient\host\modules\fetch_metadata)
275-    Checking apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
276:error: field `0` is never read
277-  --> src\session.rs:58:12
278-   |
279-58 |     Native(PathBuf),
280-   |     ------ ^^^^^^^
281-   |     |
282-   |     field in this variant
283-   |
284-   = note: `-D dead-code` implied by `-D warnings`
285-   = help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`
286-help: consider changing the field to be of unit type to suppress this warning while preserving the field numbering, or remove the field
287-   |
288-58 -     Native(PathBuf),
289-58 +     Native(()),
290-   |
291-
292:error: could not compile `apiclient-host` (bin "apiclient-host" test) due to 1 previous error
293-warning: build failed, waiting for other jobs to finish...
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 101
seconds: 1344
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
    `-p apiclient-net --test net_process_ends`
```
reasons:
```
180-test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
181-
182-     Running ..\..\testing\native\net_process_ends.rs (target\host-dev\deps\net_process_ends-e764e27774eb5e99.exe)
183:@E {"phase":"assert","cond":"panic","at":"sandbox\\src\\windows\\spawn.rs:639","reason":"CreateProcessAsUserW failed: The system could not find the environment option that was entered. (os error 203)"}
184:error: test failed, to rerun pass `-p apiclient-net --test net_process_ends`
185-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_sandbox-2d09f164f68d7bc8.exe)
186-
187-running 3 tests
188-test frame::tests::an_oversized_length_is_refused_before_its_payload ... ok
189-test frame::tests::a_stream_ending_inside_a_frame_is_refused ... ok
190-test frame::tests::frames_split_anywhere_arrive_whole_and_in_order ... ok
191-
192-test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
193-
194-     Running unittests src\lib.rs (target\host-dev\deps\apiclient_zone-ed5afea893524d4f.exe)
195-
196-running 7 tests
197-test chrome_request::tests::measured_preflight_order ... ok
198-test chrome_request::tests::measured_orders ... ok
199-test cors::tests::check ... ok
200-test cors_preflight::tests::judgement_and_cache ... ok
201-test pending::tests::a_line_and_its_refusals ... ok
202-test pending::tests::content ... ok
203-test xhr_send::tests::grammar ... ok
204-
205-test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
206-
207-     Running unittests src\lib.rs (target\host-dev\deps\cookie_jar-7e837fe6f6dd7aaa.exe)
208-
209-running 3 tests
--
311-
312-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
313-
314:error: 1 target failed:
315-    `-p apiclient-net --test net_process_ends`
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 127
seconds: 12
```
   Compiling windows-sys v0.61.2
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 9.83s
     Running `target\host-dev\examples\sandbox_probe.exe`
@E {"phase":"assert","cond":"panic","at":"sandbox\\src\\windows\\spawn.rs:639","reason":"CreateProcessAsUserW failed: The system could not find the environment option that was entered. (os error 203)"}
error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 0xc0000409, STATUS_STACK_BUFFER_OVERRUN)
```
reasons:
```
2-   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
3-    Finished `host-dev` profile [optimized + debuginfo] target(s) in 9.83s
4-     Running `target\host-dev\examples\sandbox_probe.exe`
5:@E {"phase":"assert","cond":"panic","at":"sandbox\\src\\windows\\spawn.rs:639","reason":"CreateProcessAsUserW failed: The system could not find the environment option that was entered. (os error 203)"}
6:error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 0xc0000409, STATUS_STACK_BUFFER_OVERRUN)
```

red steps: 4
