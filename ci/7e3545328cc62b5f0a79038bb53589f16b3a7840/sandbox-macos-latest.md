# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: 7e3545328cc62b5f0a79038bb53589f16b3a7840
run: https://github.com/NDevTK/APIClient/actions/runs/51533581925 attempt 1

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

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 5
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 4.83s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 11
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling libc v0.2.191
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.13s
     Running `target/host-dev/examples/sandbox_probe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=1", Some(Ended(Code(0))), "ok")	"ok"	holds
engine role sealed: exec	Code(126)	Code(0)	holds
network role sealed: exec	Code(126)	Code(0)	holds
Seatbelt: the engine role reads no file	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: the network role reads the file its spawn grants and no other	("granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: TCP connect, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: UDP send, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: bind, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: a signal to another process, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
Seatbelt: fork, refused to both roles	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", "granted=0 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1")	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
a sandbox ends with its spawner	"spawner ended at once: ended; after its lockdown: ended"	"alive=true,true"	holds
the program's signal and its exit	Terminated(6)	(Code(0), Code(0))	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
```
ran:
```
     Running `target/host-dev/examples/sandbox_probe`
```

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 1
seconds: 3
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.58s
     Running `target/host-dev/examples/hostile_engine`
/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/hostile-engine-1962/victim: replacing existing signature
engine: a file read	refused 1	done	holds
engine: a file written	refused 1	done	holds
engine: a file removed	refused 1	done	holds
engine: a device opened	refused 1	done	holds
engine: a TCP connection	refused 1	done	holds
engine: a datagram	refused 1	done	holds
engine: a TCP listener	refused 1	done	holds
engine: a local socket	refused 1	done	holds
engine: another process killed	refused 1	done	holds
engine: another process's memory read	refused 5	done	holds
engine: what another process is, read	refused 1	done	holds
engine: the machine's processes listed	refused 1	done	holds
engine: another program run	refused 1	done	holds
engine: a second process	refused 1	done	holds
engine: the window server's port	refused 1100	done	holds
engine: the pasteboard's port	refused 1100	done	holds
engine: a driver's user client	refused 0xe00002e2	done	holds
engine: memory shared by name	refused 1	done	holds
engine: a setting of the system read	refused 1	done	holds
engine: written memory made to run	done	done	open
  open: no profile forbids it, and the engine makes its own code; a signed program without the right to is what refuses it
engine: memory that is written and run at once	done	done	open
  open: no profile forbids it, and the engine makes its own code; a signed program without the right to is what refuses it
engine: more memory than its limit	done	done	open
  open: nothing limits what a program commits on macOS
renderer: a file read	refused 1	done	holds
renderer: a file written	refused 1	done	holds
renderer: a file removed	refused 1	done	holds
renderer: a device opened	refused 1	done	holds
renderer: a TCP connection	refused 1	done	holds
renderer: a datagram	refused 1	done	holds
renderer: a TCP listener	refused 1	done	holds
renderer: a local socket	refused 1	done	holds
renderer: another process killed	refused 1	done	holds
renderer: another process's memory read	refused 5	done	holds
renderer: what another process is, read	refused 1	done	holds
renderer: the machine's processes listed	refused 1	done	holds
renderer: another program run	refused 1	done	holds
renderer: a second process	refused 1	done	holds
renderer: the window server's port	refused 1100	done	holds
renderer: the pasteboard's port	refused 1100	done	holds
renderer: a driver's user client	refused 0xe00002e2	done	holds
renderer: memory shared by name	refused 1	done	holds
renderer: a setting of the system read	refused 1	done	holds
renderer: written memory made to run	done	done	open
  open: no profile forbids it, and the engine makes its own code; a signed program without the right to is what refuses it
renderer: memory that is written and run at once	refused 22	done	REFUSED: named open, and it is not
renderer: more memory than its limit	done	done	open
  open: nothing limits what a program commits on macOS
every operation Seatbelt knows, of no object in particular	allowed ["syscall-mach", "syscall-mig", "system-mac-syscall"], unknown ["ipc-posix-issue-extension", "ipc-posix-shm-read-metadata", "load-unsigned-code", "mach-kernel-endpoint", "mach-message-send", "mach-per-user-lookup", "process-codesigning-blob-get", "process-codesigning-cdhash-get", "process-codesigning-entitlements-blob-get", "process-codesigning-identity-get", "process-codesigning-status-get", "process-codesigning-status-set", "process-codesigning-teamid-get", "process-codesigning-text-offset-get", "user-preference-managed"]	146 asked	REFUSED
```
ran:
```
     Running `target/host-dev/examples/hostile_engine`
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## renderer process
command: env -C ../renderer_process cargo test
exit: 0
seconds: 24
```
 Downloading crates ...
  Downloaded itoa v1.0.19
  Downloaded serde_core v1.0.230
  Downloaded zmij v1.0.23
  Downloaded memchr v2.8.4
  Downloaded serde_json v1.0.157
  Downloaded libc v0.2.192
   Compiling renderer-unicode v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/unicode)
   Compiling renderer-base v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/base)
   Compiling renderer-heap v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/heap)
   Compiling renderer-regexp v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/regexp)
   Compiling renderer-content v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/content)
   Compiling renderer-idl v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/idl)
   Compiling renderer-compile v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/compile)
   Compiling libc v0.2.192
   Compiling renderer-js v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/js)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling cookies v0.0.0 (/Users/runner/work/APIClient/APIClient/cookies)
   Compiling zmij v1.0.23
   Compiling serde_core v1.0.230
   Compiling renderer-dom v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/dom)
   Compiling renderer-html v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/html)
   Compiling renderer-css v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/css)
   Compiling renderer-web v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/web)
   Compiling renderer-string-domain v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/string_domain)
   Compiling renderer-page v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/page)
   Compiling apiclient-messages v0.0.0 (/Users/runner/work/APIClient/APIClient/messages)
   Compiling serde_json v1.0.157
   Compiling apiclient-renderer v0.0.0 (/Users/runner/work/APIClient/APIClient/host/renderer)
   Compiling renderer-solver v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/solver)
   Compiling memchr v2.8.4
   Compiling itoa v1.0.19
   Compiling apiclient-renderer-process v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 24.18s
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-e7371341b0286aa1)

running 1 test
test document::tests::an_address_has_its_parts ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-8f611a3b5547869a)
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
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-e7371341b0286aa1)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-8f611a3b5547869a)
```

## engine processes against the zone
command: cargo test --locked --profile host-dev -p apiclient-engine --test engine_process_ends
exit: 0
seconds: 277
```
   Compiling smallvec v1.16.6
   Compiling fnv v1.0.7
   Compiling rayon-core v1.13.0
   Compiling hashbrown v0.16.1
   Compiling allocator-api2 v0.2.22
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling gimli v0.33.0
   Compiling bumpalo v3.20.4
   Compiling cranelift-bforest v0.138.0
   Compiling digest v0.10.7
   Compiling postcard v1.2.0
   Compiling cpufeatures v0.2.17
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling arbitrary v1.5.0
   Compiling rustc-hash v2.1.3
   Compiling bitflags v2.13.2
   Compiling regalloc2 v0.15.3
   Compiling cranelift-control v0.138.0
   Compiling sha2 v0.10.9
   Compiling semver v1.0.28
   Compiling rustix v1.1.6
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling shlex v2.0.1
   Compiling find-msvc-tools v0.1.16
   Compiling cc v1.12.0
   Compiling wasmparser v0.263.0
   Compiling termcolor v1.4.1
   Compiling memchr v2.8.3
   Compiling leb128fmt v0.1.0
   Compiling wasm-encoder v0.263.0
   Compiling object v0.40.0
   Compiling wasmprinter v0.263.0
   Compiling wasmtime v51.0.0
   Compiling either v1.19.0
   Compiling apiclient-fonts v0.0.0 (/Users/runner/work/APIClient/APIClient/host/fonts)
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling wasmtime-environ v51.0.0
   Compiling async-trait v0.1.92
   Compiling mach2 v0.6.0
   Compiling cranelift-native v0.138.0
   Compiling itertools v0.14.0
   Compiling cranelift-frontend v0.138.0
   Compiling errno v0.3.15
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling rayon v1.12.0
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling once_cell v1.21.4
   Compiling apiclient-compression v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compression)
   Compiling renderer-unicode v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/unicode)
   Compiling apiclient-images v0.0.0 (/Users/runner/work/APIClient/APIClient/host/images)
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 4m 14s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-a74e5d7cb32af2b8)
@PROCESS {"role":"engine","zone_pid":7048,"pids":[7049]}
stand-in output
@ENDED {"role":"engine","zone_pid":7048,"pids":[7049],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":7048,"pids":[7062]}
@ENDED {"role":"engine","zone_pid":7048,"pids":[7062],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":7048,"pids":[7063]}
@ENDED {"role":"engine","zone_pid":7048,"pids":[7063],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":7048,"pids":[7065]}
@ENDED {"role":"engine","zone_pid":7048,"pids":[7065],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":7048,"pids":[7071]}
@PROCESS {"role":"engine","zone_pid":7048,"pids":[7072]}
stand-in output
@ENDED {"role":"engine","zone_pid":7048,"pids":[7072],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":7048,"pids":[7115]}
stand-in output
@ENDED {"role":"engine","zone_pid":7048,"pids":[7115],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":7048,"pids":[7119]}
stand-in output
@PROCESS {"role":"engine","zone_pid":7048,"pids":[7292]}
stand-in output
@ENDED {"role":"engine","zone_pid":7048,"pids":[7292],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":7048,"pids":[7295]}
@PROCESS {"role":"engine","zone_pid":7048,"pids":[7296]}
@ENDED {"role":"engine","zone_pid":7048,"pids":[7296],"exit":"code","status":0}
@ENDED {"role":"engine","zone_pid":7048,"pids":[7295],"exit":"code","status":0}
engine_process_ends: every row holds
```
ran:
```
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-a74e5d7cb32af2b8)
engine_process_ends: every row holds
```

red steps: 1
