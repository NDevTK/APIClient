# host matrix
runner: Linux X64 (ubuntu26 20261122.9.1)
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
host: x86_64-unknown-linux-gnu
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
Diff in /home/runner/work/APIClient/APIClient/host/src/operations.rs:117:
 
     #[test]
     fn records_are_read_as_input() {
-        let ok = parse("windowproxy.get\td2\td1:0:3\tderived,undriven,unpinned\t-\tlength").unwrap();
+        let ok =
+            parse("windowproxy.get\td2\td1:0:3\tderived,undriven,unpinned\t-\tlength").unwrap();
         assert_eq!((ok.verb, ok.target), ("windowproxy.get", "d2"));
         assert_eq!(ok.marks, "derived,undriven,unpinned");
         assert!(
Diff in /home/runner/work/APIClient/APIClient/host/src/session.rs:77:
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
Diff in /home/runner/work/APIClient/APIClient/host/src/session.rs:421:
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
Diff in /home/runner/work/APIClient/APIClient/host/src/session.rs:596:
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
Diff in /home/runner/work/APIClient/APIClient/host/src/session.rs:608:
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
exit: 0
seconds: 112
```
    Checking cranelift-entity v0.138.0
    Checking block-buffer v0.10.4
    Checking crypto-common v0.1.7
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
    Checking hashbrown v0.16.1
    Checking allocator-api2 v0.2.22
    Checking fnv v1.0.7
    Checking memchr v2.8.3
    Checking bitflags v2.13.2
    Checking gimli v0.33.0
    Checking bumpalo v3.20.4
    Checking cranelift-bforest v0.138.0
    Checking digest v0.10.7
    Checking postcard v1.2.0
    Checking tinystr v0.8.5
    Checking cpufeatures v0.2.17
   Compiling find-msvc-tools v0.1.16
   Compiling serde_json v1.0.154
    Checking utf_types v1.0.0
   Compiling shlex v2.0.1
    Checking arbitrary v1.5.0
    Checking litemap v0.8.3
   Compiling wasmtime-internal-cranelift v51.0.0
    Checking rustc-hash v2.1.3
    Checking writeable v0.6.4
    Checking regalloc2 v0.15.3
    Checking icu_locale_core v2.4.0
    Checking cranelift-control v0.138.0
   Compiling cc v1.12.0
    Checking utf8_iter v1.1.0
    Checking sha2 v0.10.9
    Checking potential_utf v0.1.6
    Checking zerotrie v0.2.5
    Checking semver v1.0.28
    Checking wasmparser v0.263.0
    Checking icu_provider v2.4.0
    Checking icu_collections v2.4.0
   Compiling wasmtime v51.0.0
    Checking termcolor v1.4.1
    Checking leb128fmt v0.1.0
    Checking wasm-encoder v0.263.0
    Checking wasmprinter v0.263.0
    Checking object v0.40.0
   Compiling async-trait v0.1.92
    Checking either v1.19.0
    Checking apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
    Checking wasmtime-internal-component-util v51.0.0
    Checking wasmtime-environ v51.0.0
    Checking icu_normalizer v2.4.0
    Checking icu_properties v2.4.0
    Checking apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Checking linux-raw-sys v0.12.1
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
    Checking memfd v0.6.6
    Checking wasmtime-internal-jit-icache-coherence v51.0.0
    Checking itoa v1.0.19
    Checking once_cell v1.21.4
    Checking url v2.5.8
    Checking mime_sniff v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/mime_sniff)
    Checking base64 v0.22.1
    Checking apiclient-zone v0.0.0 (/home/runner/work/APIClient/APIClient/host/zone)
    Checking public_suffix v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/public_suffix)
    Checking apiclient-engine v0.0.0 (/home/runner/work/APIClient/APIClient/host/engine)
    Checking apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
    Checking base64 v0.23.1
    Checking sfv v0.16.1
    Checking cookie_jar v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/cookie_jar)
    Checking fetch_metadata v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
    Checking http_cache v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/http_cache)
    Checking apiclient-host v0.0.0 (/home/runner/work/APIClient/APIClient/host)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1m 51s
```

## apparmor profile
command: sudo bash sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/host/target/host-dev/**
exit: 0
seconds: 0
```
```

## test
command: cargo test --locked --profile host-dev --workspace --exclude apiclient-net-process --no-fail-fast
exit: 0
seconds: 405
```
test tests::vary_and_invalidation ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/host-dev/deps/mime_sniff-cefd7646129bd5f2)

running 2 tests
test tests::computed_types ... ok
test tests::parse_and_serialize ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/host-dev/deps/public_suffix-0b01462b637a1141)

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
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 0.47s
     Running `target/host-dev/examples/sandbox_probe`
landlock ABI	Some(8)
no_new_privs	Exit(1)	Exit(0)	holds
seccomp-bpf allowlist	Signal(31)	Exit(0)	holds
seccomp-bpf argument rule	Signal(31)	Exit(0)	holds
landlock filesystem	Exit(13)	Exit(0)	holds
landlock TCP connect	Exit(13)	Exit(0)	holds
landlock signal scope	Exit(1)	Exit(0)	holds
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
engine role sealed: exec	Terminated(31)	Code(0)	holds
network role sealed: exec	Terminated(31)	Code(0)	holds
namespaces: pid 2 under an init, uid 0 mapped, no capabilities	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=0 tcp=0 capeff=0"	holds
network namespace	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=0 tcp=0 capeff=0"	holds
empty root	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=0 tcp=0 capeff=0"	holds
init reports the program's exit	Code(0)	Code(0)	holds
init reports the program's signal	Terminated(6)	Code(0)	holds
```

red steps: 1
