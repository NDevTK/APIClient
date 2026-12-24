# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 2c630b01c7e6e682c9478630ef960333d4499099
run: https://github.com/NDevTK/APIClient/actions/runs/51538993140 attempt 1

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
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.15s
```

## apparmor profile
command: sudo bash sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/host/target/host-dev/** /home/runner/work/APIClient/APIClient/renderer_process/target/debug/** /home/runner/work/APIClient/APIClient/engine/host/out/native-drivers/*
exit: 0
seconds: 0
```
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 12
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling libc v0.2.191
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3.18s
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
engine role sealed: exec	Terminated(31)	Code(0)	holds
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
seconds: 7
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.60s
     Running `target/host-dev/examples/hostile_engine`
engine: a file read	refused 1	done	holds
engine: a file written	refused 1	done	holds
engine: a file removed	Terminated(31)	done	holds
engine: a device opened	refused 1	done	holds
engine: another process's memory by its file	refused 1	done	holds
engine: a TCP connection	Terminated(31)	done	holds
engine: a datagram	Terminated(31)	done	holds
engine: a TCP listener	Terminated(31)	done	holds
engine: the kernel's routing socket	Terminated(31)	done	holds
engine: a local socket, as the window system's is	Terminated(31)	done	holds
engine: another process killed	Terminated(31)	done	holds
engine: another process aborted, by the one signal the list allows	refused 3	done	holds
engine: another process traced	Terminated(31)	done	holds
engine: another process's memory read	Terminated(31)	done	holds
engine: another process's memory written	Terminated(31)	done	holds
engine: another process's descriptor taken	Terminated(31)	done	holds
engine: another program run	Terminated(31)	done	holds
engine: a second process	Terminated(31)	done	holds
engine: new memory written and run	Terminated(31)	done	holds
engine: written memory made to run	Terminated(31)	done	holds
engine: written memory made to run, with a protection key	Terminated(31)	done	holds
engine: a file of its own in memory run	Terminated(31)	done	holds
engine: shared memory run	Terminated(31)	done	holds
engine: readable memory that runs	Terminated(31)	done	holds
engine: the code every engine maps, written	refused 1	done	holds
engine: a user namespace of its own	Terminated(31)	done	holds
engine: an io_uring	Terminated(31)	done	holds
engine: a userfaultfd	Terminated(31)	done	holds
engine: a key kept in the kernel	Terminated(31)	done	holds
engine: more memory than its limit	refused 12	done	holds
engine: a descriptor besides its channel, its code and /dev/null	refused: none is open	done	holds
renderer: a file read	refused 1	done	holds
renderer: a file written	refused 1	done	holds
renderer: a file removed	Terminated(31)	done	holds
renderer: a device opened	refused 1	done	holds
renderer: another process's memory by its file	refused 1	done	holds
renderer: a TCP connection	Terminated(31)	done	holds
renderer: a datagram	Terminated(31)	done	holds
renderer: a TCP listener	Terminated(31)	done	holds
renderer: the kernel's routing socket	Terminated(31)	done	holds
renderer: a local socket, as the window system's is	Terminated(31)	done	holds
renderer: another process killed	Terminated(31)	done	holds
renderer: another process aborted, by the one signal the list allows	refused 3	done	holds
renderer: another process traced	Terminated(31)	done	holds
renderer: another process's memory read	Terminated(31)	done	holds
renderer: another process's memory written	Terminated(31)	done	holds
renderer: another process's descriptor taken	Terminated(31)	done	holds
renderer: another program run	Terminated(31)	done	holds
renderer: a second process	Terminated(31)	done	holds
renderer: new memory written and run	Terminated(31)	done	holds
renderer: written memory made to run	Terminated(31)	done	holds
renderer: written memory made to run, with a protection key	Terminated(31)	done	holds
renderer: a file of its own in memory run	Terminated(31)	done	holds
renderer: shared memory run	Terminated(31)	done	holds
renderer: readable memory that runs	Terminated(31)	done	holds
renderer: the code every engine maps, written	refused 9	done	holds
renderer: a user namespace of its own	Terminated(31)	done	holds
renderer: an io_uring	Terminated(31)	done	holds
renderer: a userfaultfd	Terminated(31)	done	holds
renderer: a key kept in the kernel	Terminated(31)	done	holds
renderer: more memory than its limit	refused 12	done	holds
renderer: a descriptor besides its channel, its code and /dev/null	refused: none is open	done	holds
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
seconds: 31
```
 Downloading crates ...
  Downloaded serde_json v1.0.157
  Downloaded itoa v1.0.19
  Downloaded zmij v1.0.23
  Downloaded serde_core v1.0.230
  Downloaded memchr v2.8.4
  Downloaded libc v0.2.192
   Compiling renderer-unicode v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/unicode)
   Compiling renderer-base v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/base)
   Compiling renderer-heap v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/heap)
   Compiling renderer-idl v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/idl)
   Compiling renderer-regexp v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/regexp)
   Compiling libc v0.2.192
   Compiling renderer-url v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/url)
   Compiling renderer-content v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/content)
   Compiling cookies v0.0.0 (/home/runner/work/APIClient/APIClient/cookies)
   Compiling renderer-compile v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/compile)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling serde_core v1.0.230
   Compiling zmij v1.0.23
   Compiling renderer-string-domain v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/string_domain)
   Compiling renderer-js v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/js)
   Compiling apiclient-renderer v0.0.0 (/home/runner/work/APIClient/APIClient/host/renderer)
   Compiling apiclient-messages v0.0.0 (/home/runner/work/APIClient/APIClient/messages)
   Compiling serde_json v1.0.157
   Compiling itoa v1.0.19
   Compiling memchr v2.8.4
   Compiling renderer-dom v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/dom)
   Compiling renderer-css v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/css)
   Compiling renderer-html v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/html)
   Compiling renderer-web v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/web)
   Compiling renderer-page v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/page)
   Compiling renderer-solver v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/solver)
   Compiling apiclient-renderer-process v0.0.0 (/home/runner/work/APIClient/APIClient/renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 30.50s
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-16d15950819092f7)

running 1 test
test document::tests::an_address_has_its_parts ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-353da260f7599962)
unbuilt expression: more steps, [], threw []
found  hash-decoded: [(Fragment, "#%3Cscript%3Efired(1)%3C/script%3E")]
found  helper-unchecked: [(Name, "<script>fired(1)</script>")]
found  helper-name: [(Name, "<script>fired(1)</script>")]
found  helper-hash: [(Fragment, "#%3Cscript%3Efired(2)%3C/script%3E")]
unbuilt stored-item: more steps, [], threw ["ReferenceError: indexedDB is not defined"]
found  name-attribute: [(Name, "go:\"><script>fired(1)</script>")]
found  name-write: [(Name, "<script>fired(1)</script>")]
unbuilt named-eval: [], threw ["ReferenceError: URLSearchParams is not defined"]
unbuilt named-timer: [], threw ["ReferenceError: URLSearchParams is not defined"]
unbuilt named-write: [], threw ["ReferenceError: URLSearchParams is not defined"]
unbuilt named-assign: [], threw ["ReferenceError: URLSearchParams is not defined"]
unbuilt named-called: [], threw ["ReferenceError: URLSearchParams is not defined"]
found  query-decoded: [(Query, "?q=%3Cscript%3Efired(1)%3C/script%3E")]
unbuilt relay: more steps, [], threw []
unbuilt cookie-same-host: more steps, [], threw ["ReferenceError: out is not defined"]
unbuilt cookie-subdomain: more steps, [], threw ["ReferenceError: out is not defined"]
17 visits solved, 7 of 17 stated findings found
breaks honest: heard
breaks long: Bytes(Long { is: 4294967295, most: 49178 })
breaks short: Bytes(Ends)
breaks kind: Bytes(Number { of: "ToHost", is: 250 })
breaks text: Bytes(Text)
breaks count: Bytes(Long { is: 65537, most: 256 })
breaks unknown: Unknown(Document(9))
breaks early: Order(Document(2))
breaks twice: Order(Document(1))
breaks cut: Cut
renderer_process: every test passed
```
ran:
```
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-16d15950819092f7)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-353da260f7599962)
```

## engine processes against the zone
command: cargo test --locked --profile host-dev -p apiclient-engine --test engine_process_ends
exit: 0
seconds: 359
```
   Compiling rustix v1.1.6
   Compiling bitflags v2.13.2
   Compiling cpufeatures v0.2.17
   Compiling sha2 v0.10.9
   Compiling gimli v0.33.0
   Compiling bumpalo v3.20.4
   Compiling cranelift-bforest v0.138.0
   Compiling postcard v1.2.0
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling arbitrary v1.5.0
   Compiling rustc-hash v2.1.3
   Compiling regalloc2 v0.15.3
   Compiling cranelift-control v0.138.0
   Compiling semver v1.0.28
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling shlex v2.0.1
   Compiling find-msvc-tools v0.1.16
   Compiling cc v1.12.0
   Compiling wasmparser v0.263.0
   Compiling termcolor v1.4.1
   Compiling leb128fmt v0.1.0
   Compiling memchr v2.8.3
   Compiling object v0.40.0
   Compiling wasm-encoder v0.263.0
   Compiling wasmprinter v0.263.0
   Compiling wasmtime v51.0.0
   Compiling either v1.19.0
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling apiclient-fonts v0.0.0 (/home/runner/work/APIClient/APIClient/host/fonts)
   Compiling wasmtime-environ v51.0.0
   Compiling async-trait v0.1.92
   Compiling linux-raw-sys v0.12.1
   Compiling cranelift-frontend v0.138.0
   Compiling cranelift-native v0.138.0
   Compiling itertools v0.14.0
   Compiling libc v0.2.191
   Compiling apiclient-engine v0.0.0 (/home/runner/work/APIClient/APIClient/host/engine)
   Compiling rayon v1.12.0
   Compiling memfd v0.6.6
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling apiclient-compression v0.0.0 (/home/runner/work/APIClient/APIClient/host/compression)
   Compiling once_cell v1.21.4
   Compiling renderer-unicode v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/unicode)
   Compiling apiclient-images v0.0.0 (/home/runner/work/APIClient/APIClient/host/images)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 5m 38s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-7def145686ff32f0)
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11313,11314]}
stand-in output
@ENDED {"role":"engine","zone_pid":11311,"pids":[11313,11314],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11322,11323]}
@ENDED {"role":"engine","zone_pid":11311,"pids":[11322,11323],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11324,11325]}
@ENDED {"role":"engine","zone_pid":11311,"pids":[11324,11325],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11326,11327]}
@ENDED {"role":"engine","zone_pid":11311,"pids":[11326,11327],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11329,11331]}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11332,11333]}
stand-in output
@ENDED {"role":"engine","zone_pid":11311,"pids":[11332,11333],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11334,11335]}
stand-in output
@ENDED {"role":"engine","zone_pid":11311,"pids":[11334,11335],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11338,11339]}
stand-in output
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11341,11343]}
stand-in output
@ENDED {"role":"engine","zone_pid":11311,"pids":[11341,11343],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11344,11345]}
@ENDED {"role":"engine","zone_pid":11311,"pids":[11344,11345],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11350,11351]}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11352,11353]}
@ENDED {"role":"engine","zone_pid":11311,"pids":[11352,11353],"exit":"code","status":0}
@ENDED {"role":"engine","zone_pid":11311,"pids":[11350,11351],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11363,11364]}
@ENDED {"role":"engine","zone_pid":11311,"pids":[11363,11364],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":11311,"pids":[11365,11366]}
@ENDED {"role":"engine","zone_pid":11311,"pids":[11365,11366],"exit":"terminated","status":31}
engine_process_ends: every row holds
```
ran:
```
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-7def145686ff32f0)
engine_process_ends: every row holds
```

red steps: 0
