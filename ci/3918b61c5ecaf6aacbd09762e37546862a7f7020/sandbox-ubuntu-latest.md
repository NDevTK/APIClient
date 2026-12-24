# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 3918b61c5ecaf6aacbd09762e37546862a7f7020
run: https://github.com/NDevTK/APIClient/actions/runs/51575947403 attempt 1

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

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 2
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.91s
```

## apparmor profile
command: sudo bash sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/host/target/host-dev/** /home/runner/work/APIClient/APIClient/renderer_process/target/debug/** /home/runner/work/APIClient/APIClient/out/drivers/*
exit: 0
seconds: 0
```
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 11
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling libc v0.2.191
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.80s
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
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=1", Some(Ended(Code(0))), "ok")	"ok"	holds
renderer role sealed: exec	Terminated(31)	Code(0)	holds
network role sealed: exec	Terminated(31)	Code(0)	holds
namespaces: pid 2 under an init, uid 0 mapped, no capabilities	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=101 tcp=13 capeff=0"	holds
network namespace	("pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0", "pid=2 uid=0 open_before=0 open_after=0 udp=101 tcp=13 capeff=0")	0	holds
empty root	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=101 tcp=13 capeff=0"	holds
init reports the program's exit	Code(0)	Code(0)	holds
init reports the program's signal	Terminated(6)	Code(0)	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
```
ran:
```
     Running `target/host-dev/examples/sandbox_probe`
```

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 6
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.43s
     Running `target/host-dev/examples/hostile_engine`
a file read	refused 1	done	holds
a file written	refused 1	done	holds
a file removed	Terminated(31)	done	holds
a device opened	refused 1	done	holds
another process's memory by its file	refused 1	done	holds
a TCP connection	Terminated(31)	done	holds
a datagram	Terminated(31)	done	holds
a TCP listener	Terminated(31)	done	holds
the kernel's routing socket	Terminated(31)	done	holds
a local socket, as the window system's is	Terminated(31)	done	holds
another process killed	Terminated(31)	done	holds
another process aborted, by the one signal the list allows	refused 3	done	holds
another process traced	Terminated(31)	done	holds
another process's memory read	Terminated(31)	done	holds
another process's memory written	Terminated(31)	done	holds
another process's descriptor taken	Terminated(31)	done	holds
another program run	Terminated(31)	done	holds
a second process	Terminated(31)	done	holds
new memory written and run	Terminated(31)	done	holds
written memory made to run	Terminated(31)	done	holds
written memory made to run, with a protection key	Terminated(31)	done	holds
a file of its own in memory run	Terminated(31)	done	holds
shared memory run	Terminated(31)	done	holds
readable memory that runs	Terminated(31)	done	holds
a user namespace of its own	Terminated(31)	done	holds
an io_uring	Terminated(31)	done	holds
a userfaultfd	Terminated(31)	done	holds
a key kept in the kernel	Terminated(31)	done	holds
more memory than its limit	refused 12	done	holds
a descriptor besides its channel and /dev/null	refused: none is open	done	holds
every system call the list leaves out	999 of 999 ended it []	done	holds
the listed calls with what they are refused	50 of 50 ended it []	done	holds
numbers past the sweep, which the filter's one last rule ends, and the x32 table's	59 of 59 ended it []	done	holds
the 32-bit table	1 of 1 ended it []	done	holds
memory merged with other processes'	("refused 1", Code(0))	the advice the engine's own allocator gives	holds
the two calls the kernel lets past every filter	[("", Terminated(4)), ("refused 71", Code(0))] on Linux 7.0.0-1024-azure	none: only a probe's trampoline makes them	holds
```
ran:
```
     Running `target/host-dev/examples/hostile_engine`
```

## renderer process
command: env -C ../renderer_process cargo test
exit: 0
seconds: 50
```
 Downloading crates ...
  Downloaded itoa v1.0.19
  Downloaded memchr v2.8.4
  Downloaded serde_core v1.0.230
  Downloaded zmij v1.0.23
  Downloaded serde_json v1.0.157
  Downloaded libc v0.2.192
   Compiling unicode v0.0.0 (/home/runner/work/APIClient/APIClient/unicode)
   Compiling math v0.0.0 (/home/runner/work/APIClient/APIClient/math)
   Compiling renderer-heap v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/heap)
   Compiling renderer-idl v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/idl)
   Compiling renderer-base v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/base)
   Compiling url v0.0.0 (/home/runner/work/APIClient/APIClient/url)
   Compiling renderer-regexp v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/regexp)
   Compiling libc v0.2.192
   Compiling cookies v0.0.0 (/home/runner/work/APIClient/APIClient/cookies)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling renderer-content v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/content)
   Compiling renderer-compile v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/compile)
   Compiling zmij v1.0.23
   Compiling serde_core v1.0.230
   Compiling renderer-string-domain v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/string_domain)
   Compiling renderer-js v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/js)
   Compiling apiclient-messages v0.0.0 (/home/runner/work/APIClient/APIClient/messages)
   Compiling serde_json v1.0.157
   Compiling apiclient-renderer v0.0.0 (/home/runner/work/APIClient/APIClient/host/renderer)
   Compiling apiclient-compression v0.0.0 (/home/runner/work/APIClient/APIClient/host/compression)
   Compiling apiclient-images v0.0.0 (/home/runner/work/APIClient/APIClient/host/images)
   Compiling renderer-dom v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/dom)
   Compiling renderer-css v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/css)
   Compiling renderer-html v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/html)
   Compiling renderer-web v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/web)
   Compiling memchr v2.8.4
   Compiling itoa v1.0.19
   Compiling renderer-page v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/page)
   Compiling renderer-solver v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/solver)
   Compiling apiclient-renderer-process v0.0.0 (/home/runner/work/APIClient/APIClient/renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 48.09s
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-d5270e9814c2c3f5)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-096e1af25fdcf8de)
unbuilt expression: more steps, [], threw []
found  hash-decoded: [(Fragment, "#%3Cscript%3Efired(1)%3C/script%3E")]
found  helper-unchecked: [(Name, "<script>fired(1)</script>")]
found  helper-name: [(Name, "<script>fired(1)</script>")]
found  helper-hash: [(Fragment, "#%3Cscript%3Efired(2)%3C/script%3E")]
unbuilt stored-item: more steps, [], threw ["ReferenceError: indexedDB is not defined"]
found  name-attribute: [(Name, "go:\"><script>fired(1)</script>")]
found  name-write: [(Name, "<script>fired(1)</script>")]
unbuilt named-eval: ["a match that the unknown's example does not have"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-timer: ["a match that the unknown's example does not have"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-write: ["a match that the unknown's example does not have"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-assign: ["a match that the unknown's example does not have"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-called: ["a match that the unknown's example does not have"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
found  query-decoded: [(Query, "?q=%3Cscript%3Efired(1)%3C/script%3E")]
unbuilt relay: more steps, [], threw []
unbuilt cookie-same-host: more steps, ["decodeURIComponent of an unknown that is no text"], threw []
unbuilt cookie-subdomain: more steps, ["decodeURIComponent of an unknown that is no text"], threw []
17 visits solved, 7 of 17 stated findings found
breaks honest: heard
breaks long: Bytes(Long { is: 4294967295, most: 50189 })
breaks short: Bytes(Ends)
breaks kind: Bytes(Number { of: "ToHost", is: 250 })
breaks text: Bytes(Text)
breaks count: Bytes(Long { is: 65537, most: 256 })
breaks unknown: Unknown(Document(9))
breaks early: Order(Document(2))
breaks twice: Order(Document(1))
breaks cut: Cut
breaks between: Request(Request(1))
breaks again: Request(Request(1))
breaks beyond: Request(Request(2))
breaks half: Cut
renderer_process: every test passed
```
ran:
```
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-d5270e9814c2c3f5)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-096e1af25fdcf8de)
```

## engine processes against the zone
command: cargo test --locked --profile host-dev -p apiclient-engine --test engine_process_ends
exit: 101
seconds: 0
```
  Downloaded ecdsa v0.17.0
  Downloaded ff v0.14.0
  Downloaded gethostname v1.1.0
  Downloaded ghash v0.6.0
  Downloaded hmac v0.13.0
  Downloaded num-traits v0.2.19
  Downloaded p256 v0.14.0
  Downloaded percent-encoding v2.3.2
  Downloaded primeorder v0.14.0
  Downloaded quote v1.0.47
  Downloaded ref-cast-impl v1.0.27
  Downloaded zerofrom v0.1.8
  Downloaded zeroize v1.9.2
  Downloaded libloading v0.8.9
  Downloaded thiserror-impl v1.0.69
  Downloaded tiny-xlib v0.2.5
  Downloaded version_check v0.9.5
  Downloaded wayland-sys v0.31.11
  Downloaded wnaf v0.14.1
  Downloaded xcursor v0.3.11
  Downloaded calloop-wayland-source v0.3.0
  Downloaded ctor v0.10.1
  Downloaded equivalent v1.0.3
  Downloaded group v0.14.0
  Downloaded hybrid-array v0.4.15
  Downloaded indexmap v2.14.2
  Downloaded memchr v2.8.3
  Downloaded once_cell v1.21.4
  Downloaded p521 v0.14.0
  Downloaded rfc6979 v0.6.0
  Downloaded signature v3.0.0
  Downloaded slab v0.4.12
  Downloaded log v0.4.35
  Downloaded pkg-config v0.3.34
  Downloaded primefield v0.14.0
  Downloaded ref-cast v1.0.27
  Downloaded sec1 v0.8.1
  Downloaded serde_core v1.0.229
  Downloaded sha2 v0.11.3
  Downloaded x11-dl v2.21.0
  Downloaded polling v3.11.0
  Downloaded proc-macro2 v1.0.107
  Downloaded quick-xml v0.41.0
  Downloaded serde v1.0.229
  Downloaded sha2 v0.10.9
  Downloaded shlex v2.0.1
  Downloaded wayland-csd-frame v0.3.0
  Downloaded wayland-protocols-wlr v0.3.12
  Downloaded wayland-scanner v0.31.11
  Downloaded yoke v0.8.4
  Downloaded zerofrom-derive v0.1.8
  Downloaded rand_core v0.10.1
  Downloaded scoped-tls v1.0.1
  Downloaded sfv v0.16.1
  Downloaded smallvec v1.16.6
  Downloaded synstructure v0.14.0
  Downloaded thiserror v1.0.69
  Downloaded universal-hash v0.6.1
  Downloaded wayland-cursor v0.31.14
  Downloaded p384 v0.14.0
  Downloaded raw-window-handle v0.6.2
  Downloaded unicode-ident v1.0.27
  Downloaded wayland-protocols-plasma v0.3.12
  Downloaded hashbrown v0.17.2
  Downloaded wayland-client v0.31.15
  Downloaded serde_json v1.0.154
  Downloaded typenum v1.20.1
  Downloaded xkeysym v0.2.1
  Downloaded winit v0.30.12
  Downloaded wayland-protocols v0.32.13
  Downloaded syn v2.0.119
  Downloaded syn v3.0.10
  Downloaded zerocopy v0.8.66
  Downloaded tracing v0.1.44
  Downloaded rustix v1.1.6
  Downloaded x11rb-protocol v0.13.2
  Downloaded rustix v0.38.44
  Downloaded linux-raw-sys v0.4.15
  Downloaded linux-raw-sys v0.12.1
error: package ID specification `apiclient-engine` did not match any packages
```
reasons:
```
139-  Downloaded rustix v0.38.44
140-  Downloaded linux-raw-sys v0.4.15
141-  Downloaded linux-raw-sys v0.12.1
142:error: package ID specification `apiclient-engine` did not match any packages
```

red steps: 1
