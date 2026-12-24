# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: e64f6346d15f5462951a8c1282dc2e186c4bbc0a
run: https://github.com/NDevTK/APIClient/actions/runs/51588586988 attempt 1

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
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 1.95s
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
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling libc v0.2.191
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.86s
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

## font process
command: cargo test --locked --profile host-dev -p apiclient-fonts --no-fail-fast
exit: 0
seconds: 60
```
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8624,8625]}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8626,8627]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8626,8627],"exit":"code","status":0}
ok    too-long: /tmp/fonts-too-long-8598/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8624,8625],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8628,8629]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8628,8629],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8630,8631]}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8632,8633]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8632,8633],"exit":"code","status":0}
ok    another-form: /tmp/fonts-another-form-8598/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8630,8631],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8634,8635]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8634,8635],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8636,8637]}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8638,8639]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8638,8639],"exit":"code","status":0}
ok    a-part: /tmp/fonts-a-part-8598/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8636,8637],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8640,8641]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8640,8641],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8642,8643]}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8644,8645]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8644,8645],"exit":"code","status":0}
ok    another-file: /tmp/fonts-another-file-8598/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8642,8643],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8646,8647]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8646,8647],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8649,8650]}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8651,8652]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8651,8652],"exit":"code","status":0}
ok    without-end: /tmp/fonts-without-end-8598/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8649,8650],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8653,8654]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8653,8654],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8655,8656]}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8657,8658]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8657,8658],"exit":"code","status":0}
ok    ends: /tmp/fonts-ends-8598/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8655,8656],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8659,8660]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8659,8660],"exit":"terminated","status":9}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8661,8662]}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8663,8664]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8663,8664],"exit":"code","status":0}
ok    killed: /tmp/fonts-killed-8598/fonts/b.ttf: the font process ended (Terminated(9))
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8661,8662],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8665,8666]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8665,8666],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8669,8670]}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8671,8672]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8671,8672],"exit":"code","status":0}
ok    silent: /tmp/fonts-silent-8598/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8669,8670],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":8598,"pids":[8673,8674]}
@ENDED {"role":"fonts","zone_pid":8598,"pids":[8673,8674],"exit":"code","status":0}
ok    the machine: Made { files: 53, read: 53, skipped: 0, colored: 0, fonts: 53, unread: [], refused: [] }
      Generic { kind: Standard, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(393692) bytes
      Generic { kind: Serif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(393692) bytes
      Generic { kind: SansSerif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(1), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(410820) bytes
      Generic { kind: Monospace, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(2), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(343140) bytes
      Generic { kind: SystemUi, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 1046, language: Str("ru") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 1576, language: Str("ar") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 1488, language: Str("he") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 3585, language: Str("th") }: None, None bytes
      Character { character: 2325, language: Str("hi") }: None, None bytes
      Character { character: 19968, language: Str("ja") }: None, None bytes
      Character { character: 19968, language: Str("zh-CN") }: None, None bytes
      Character { character: 19968, language: Str("zh-TW") }: None, None bytes
      Character { character: 44032, language: Str("ko") }: None, None bytes
      Character { character: 8704, language: Str("en") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 128512, language: Str("en") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
font_process: every row holds
   Doc-tests apiclient_fonts

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_fonts-d511f77c9fe65dc1)
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 24.61s
     Running ../../testing/native/font_process.rs (target/host-dev/deps/font_process-0d1d5a9a27f28a4d)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 5
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.21s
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
seconds: 52
```
  Downloaded itoa v1.0.19
  Downloaded serde_core v1.0.230
  Downloaded zmij v1.0.23
  Downloaded memchr v2.8.4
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
   Compiling renderer-content v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/content)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling cookies v0.0.0 (/home/runner/work/APIClient/APIClient/cookies)
   Compiling renderer-compile v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/compile)
   Compiling serde_core v1.0.230
   Compiling zmij v1.0.23
   Compiling renderer-string-domain v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/string_domain)
   Compiling renderer-js v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/js)
   Compiling apiclient-messages v0.0.0 (/home/runner/work/APIClient/APIClient/messages)
   Compiling apiclient-compression v0.0.0 (/home/runner/work/APIClient/APIClient/host/compression)
   Compiling apiclient-renderer v0.0.0 (/home/runner/work/APIClient/APIClient/host/renderer)
   Compiling fonts v0.0.0 (/home/runner/work/APIClient/APIClient/fonts)
   Compiling renderer-dom v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/dom)
   Compiling renderer-css v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/css)
   Compiling renderer-html v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/html)
   Compiling serde_json v1.0.157
   Compiling apiclient-images v0.0.0 (/home/runner/work/APIClient/APIClient/host/images)
   Compiling renderer-web v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/web)
   Compiling renderer-layout v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/layout)
   Compiling renderer-page v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/page)
   Compiling renderer-solver v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/solver)
   Compiling renderer-faces v0.0.0 (/home/runner/work/APIClient/APIClient/renderer/faces)
   Compiling memchr v2.8.4
   Compiling itoa v1.0.19
   Compiling apiclient-renderer-process v0.0.0 (/home/runner/work/APIClient/APIClient/renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 51.40s
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-302579b2b8b3976a)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-57aa89732f11d471)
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
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-302579b2b8b3976a)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-57aa89732f11d471)
```

red steps: 0
