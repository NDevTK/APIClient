# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: d4158ab440e71abffe80a1536773ba8aae05b7d6
run: https://github.com/NDevTK/APIClient/actions/runs/51587640558 attempt 1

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
seconds: 6
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 6.14s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 12
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling libc v0.2.191
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.66s
     Running `target/host-dev/examples/sandbox_probe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=1", Some(Ended(Code(0))), "ok")	"ok"	holds
renderer role sealed: exec	Code(126)	Code(0)	holds
network role sealed: exec	Code(126)	Code(0)	holds
Seatbelt: the renderer role reads no file	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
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

## font process
command: cargo test --locked --profile host-dev -p apiclient-fonts --no-fail-fast
exit: 0
seconds: 33
```
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2254]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2254],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2255]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2255],"exit":"code","status":0}
ok    what is in a file is kept, and a damaged list is made anew
ok    a font whose file has changed answers nothing, and one that was named stays
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2256]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2256],"exit":"code","status":0}
ok    of a collection of 1457880 bytes a font comes with 684624
ok    a file that is written to while it is open is told apart
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2257]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2257],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2258]}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2259]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2259],"exit":"code","status":0}
ok    garbage: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-garbage-2248/fonts/b.ttf: the font process said what is no message: Long { is: 4294967295, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2258],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2260]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2260],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2261]}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2262]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2262],"exit":"code","status":0}
ok    too-long: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-too-long-2248/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2261],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2263]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2263],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2264]}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2265]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2265],"exit":"code","status":0}
ok    another-form: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-form-2248/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2264],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2266]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2267]}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2268]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2268],"exit":"code","status":0}
ok    a-part: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-a-part-2248/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2267],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2269]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2269],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2270]}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2271]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2271],"exit":"code","status":0}
ok    another-file: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-file-2248/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2270],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2272]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2272],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2501]}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2502]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2502],"exit":"code","status":0}
ok    without-end: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-without-end-2248/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2501],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2503]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2503],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2504]}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2505]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2505],"exit":"code","status":0}
ok    ends: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-ends-2248/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2504],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2506]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2506],"exit":"code","status":101}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2507]}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2508]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2508],"exit":"code","status":0}
ok    killed: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-killed-2248/fonts/b.ttf: the font process ended (Code(101))
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2507],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2509]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2509],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2705]}
@PROCESS {"role":"fonts","zone_pid":2248,"pids":[2706]}
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2706],"exit":"code","status":0}
ok    silent: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-silent-2248/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":2248,"pids":[2705],"exit":"code","status":0}
font_process: every row holds
   Doc-tests apiclient_fonts

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_fonts-1f0d30e97539edcf)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s
     Running ../../testing/native/font_process.rs (target/host-dev/deps/font_process-32547ef81b492492)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 3
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.30s
     Running `target/host-dev/examples/hostile_engine`
/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/hostile-engine-2715/victim: replacing existing signature
a file read	refused 1	done	holds
a file written	refused 1	done	holds
a file removed	refused 1	done	holds
a device opened	refused 1	done	holds
a TCP connection	refused 1	done	holds
a datagram	refused 1	done	holds
a TCP listener	refused 1	done	holds
a local socket	refused 1	done	holds
another process killed	refused 1	done	holds
another process's memory read	refused 5	done	holds
what another process is, read	refused 1	done	holds
the machine's processes listed	refused 1	done	holds
another program run	refused 1	done	holds
a second process	refused 1	done	holds
the window server's port	refused 1100	done	holds
the pasteboard's port	refused 1100	done	holds
a driver's user client	refused 0xe00002e2	done	holds
memory shared by name	refused 1	done	holds
a setting of the system read	refused 1	done	holds
written memory made to run	done	done	open
  open: no profile forbids it; a signed program without the right to make code is what refuses it
memory that is written and run at once	refused 22	done	holds
more memory than its limit	done	done	open
  open: nothing limits what a program commits on macOS
every operation Seatbelt knows, of no object in particular	allowed ["syscall-mach", "syscall-mig"], unknown ["ipc-posix-issue-extension", "ipc-posix-shm-read-metadata", "load-unsigned-code", "mach-kernel-endpoint", "mach-message-send", "mach-per-user-lookup", "process-codesigning-blob-get", "process-codesigning-cdhash-get", "process-codesigning-entitlements-blob-get", "process-codesigning-identity-get", "process-codesigning-status-get", "process-codesigning-status-set", "process-codesigning-teamid-get", "process-codesigning-text-offset-get", "user-preference-managed"]	146 asked	holds
```
ran:
```
     Running `target/host-dev/examples/hostile_engine`
```

## renderer process
command: env -C ../renderer_process cargo test
exit: 0
seconds: 52
```
  Downloaded itoa v1.0.19
  Downloaded zmij v1.0.23
  Downloaded serde_core v1.0.230
  Downloaded memchr v2.8.4
  Downloaded serde_json v1.0.157
  Downloaded libc v0.2.192
   Compiling unicode v0.0.0 (/Users/runner/work/APIClient/APIClient/unicode)
   Compiling math v0.0.0 (/Users/runner/work/APIClient/APIClient/math)
   Compiling renderer-heap v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/heap)
   Compiling renderer-base v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/base)
   Compiling renderer-regexp v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/regexp)
   Compiling renderer-idl v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/idl)
   Compiling renderer-content v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/content)
   Compiling renderer-compile v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/compile)
   Compiling url v0.0.0 (/Users/runner/work/APIClient/APIClient/url)
   Compiling renderer-js v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/js)
   Compiling libc v0.2.192
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling cookies v0.0.0 (/Users/runner/work/APIClient/APIClient/cookies)
   Compiling serde_core v1.0.230
   Compiling zmij v1.0.23
   Compiling renderer-dom v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/dom)
   Compiling renderer-css v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/css)
   Compiling renderer-html v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/html)
   Compiling renderer-web v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/web)
   Compiling renderer-page v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/page)
   Compiling renderer-layout v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/layout)
   Compiling renderer-string-domain v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/string_domain)
   Compiling apiclient-messages v0.0.0 (/Users/runner/work/APIClient/APIClient/messages)
   Compiling apiclient-compression v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compression)
   Compiling fonts v0.0.0 (/Users/runner/work/APIClient/APIClient/fonts)
   Compiling serde_json v1.0.157
   Compiling apiclient-renderer v0.0.0 (/Users/runner/work/APIClient/APIClient/host/renderer)
   Compiling renderer-faces v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/faces)
   Compiling apiclient-images v0.0.0 (/Users/runner/work/APIClient/APIClient/host/images)
   Compiling renderer-solver v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/solver)
   Compiling memchr v2.8.4
   Compiling itoa v1.0.19
   Compiling apiclient-renderer-process v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 50.87s
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-d0a6962663f5270f)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-bb78186945bd64ed)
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
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-d0a6962663f5270f)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-bb78186945bd64ed)
```

red steps: 0
