# host matrix
runner: macOS ARM64 (macos26 20261123.0526.1)
revision: ea48206cac0f85154962818bdf46c6cededa12a3
run: https://github.com/NDevTK/APIClient/actions/runs/46236578235 attempt 1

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
exit: 1
seconds: 0
```
     WorldGone(Vec<u8>),
     /// qjs_perform: a cross-agent operation another instance asked of a document of this one, verbatim
     /// (remote_op.h's record), under the zone's rendezvous token.
-    Perform { token: Vec<u8>, record: Vec<u8> },
+    Perform {
+        token: Vec<u8>,
+        record: Vec<u8>,
+    },
     /// qjs_host_answer_remote: a completion a peer's timeline `world` (with its marks) produced for this
     /// instance's rendezvous `req`, in remote_object.c's grammar; answered by whether a flow took it.
     HostAnswerRemote {
Diff in /Users/runner/work/APIClient/APIClient/host/src/operations.rs:117:
 
     #[test]
     fn records_are_read_as_input() {
-        let ok = parse("windowproxy.get\td2\td1:0:3\tderived,undriven,unpinned\t-\tlength").unwrap();
+        let ok =
+            parse("windowproxy.get\td2\td1:0:3\tderived,undriven,unpinned\t-\tlength").unwrap();
         assert_eq!((ok.verb, ok.target), ("windowproxy.get", "d2"));
         assert_eq!(ok.marks, "derived,undriven,unpinned");
         assert!(
Diff in /Users/runner/work/APIClient/APIClient/host/src/session.rs:77:
     },
     WorldGone(String),
     /// A cross-agent operation the zone hands this instance to perform (qjs_perform).
-    Perform { token: String, record: String },
+    Perform {
+        token: String,
+        record: String,
+    },
     /// A peer timeline's completion for this instance's rendezvous `req` (qjs_host_answer_remote).
     Answer {
         req: u32,
Diff in /Users/runner/work/APIClient/APIClient/host/src/session.rs:421:
                         .qjs_route(record.as_bytes(), stamp.as_bytes(), due)?
                 }
                 Delivery::WorldGone(world) => me.process.qjs_world_gone(world.as_bytes())?,
-                Delivery::Perform { token, record } => {
-                    me.process.qjs_perform(token.as_bytes(), record.as_bytes())?
-                }
+                Delivery::Perform { token, record } => me
+                    .process
+                    .qjs_perform(token.as_bytes(), record.as_bytes())?,
                 Delivery::Answer {
                     req,
                     world,
Diff in /Users/runner/work/APIClient/APIClient/host/src/session.rs:596:
                 let from = self.instances[i].id;
                 refuse_unless(
                     self.operations.of(&token, from).is_some(),
-                    format!("a remoteop.exhausted names the token {token}, which this zone did not hand this instance"),
+                    format!(
+                        "a remoteop.exhausted names the token {token}, which this zone did not hand this instance"
+                    ),
                 )?;
-                let h = self.operations.take(&token).expect("the token was just found");
+                let h = self
+                    .operations
+                    .take(&token)
+                    .expect("the token was just found");
                 self.deliver(h.asker, Delivery::Exhausted(h.req));
                 Ok(())
             }
Diff in /Users/runner/work/APIClient/APIClient/host/src/session.rs:608:
                 let from = self.instances[i].id;
                 refuse_unless(
                     self.operations.of(&token, from).is_some(),
-                    format!("a remoteop.retracted names the token {token}, which this zone did not hand this instance"),
+                    format!(
+                        "a remoteop.retracted names the token {token}, which this zone did not hand this instance"
+                    ),
                 )?;
-                let h = self.operations.take(&token).expect("the token was just found");
+                let h = self
+                    .operations
+                    .take(&token)
+                    .expect("the token was just found");
                 let a = self.index_of(h.asker);
                 if self.instances[a].state == State::Done {
                     return Ok(());
```
reasons:
```
```

## clippy
command: cargo clippy --locked --profile host-dev --workspace --exclude apiclient-net-process --all-targets -- -D warnings
exit: 101
seconds: 52
```
   Compiling find-msvc-tools v0.1.16
    Checking rustc-hash v2.1.3
   Compiling rustix v1.1.6
    Checking bitflags v2.13.2
    Checking litemap v0.8.3
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking writeable v0.6.4
    Checking icu_locale_core v2.4.0
    Checking cranelift-control v0.138.0
    Checking regalloc2 v0.15.3
   Compiling cc v1.12.0
   Compiling cranelift-codegen v0.138.0
    Checking utf8_iter v1.1.0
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
    Checking wasmtime-internal-component-util v51.0.0
    Checking apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
    Checking either v1.19.0
    Checking icu_normalizer v2.4.0
    Checking icu_properties v2.4.0
    Checking wasmtime-environ v51.0.0
    Checking apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Checking mach2 v0.6.0
   Compiling ref-cast v1.0.27
    Checking idna_adapter v1.2.2
    Checking itertools v0.14.0
   Compiling ref-cast-impl v1.0.27
    Checking errno v0.3.15
    Checking percent-encoding v2.3.2
    Checking form_urlencoded v1.2.3
    Checking idna v1.1.0
    Checking rayon v1.12.0
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking once_cell v1.21.4
    Checking itoa v1.0.19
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
    Checking cranelift-native v0.138.0
    Checking cranelift-frontend v0.138.0
    Checking apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
    Checking apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
error: field `0` is never read
  --> src/session.rs:58:12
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
273-    Checking cranelift-frontend v0.138.0
274-    Checking apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
275-    Checking apiclient-host v0.0.0 (/Users/runner/work/APIClient/APIClient/host)
276:error: field `0` is never read
277-  --> src/session.rs:58:12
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
exit: 0
seconds: 157
```
test tests::vary_and_invalidation ... ok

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

```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example sandbox_probe
exit: 0
seconds: 2
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.39s
     Running `target/host-dev/examples/sandbox_probe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
engine role sealed: exec	Code(126)	Code(0)	holds
network role sealed: exec	Code(126)	Code(0)	holds
Seatbelt: the engine role reads no file	("granted=1 ungranted=1 tcp=1", Code(0))	"granted=0 ungranted=0 tcp=0"	holds
Seatbelt: the network role reads the file its spawn grants and no other	("granted=0 ungranted=1 tcp=0", Code(0))	"granted=0 ungranted=0 tcp=0"	holds
Seatbelt: TCP connect, refused to the engine role and made by the network role	("granted=1 ungranted=1 tcp=1", "granted=0 ungranted=1 tcp=0")	"granted=0 ungranted=0 tcp=0"	holds
the program's signal and its exit	Terminated(6)	(Code(0), Code(0))	holds
```

red steps: 2
