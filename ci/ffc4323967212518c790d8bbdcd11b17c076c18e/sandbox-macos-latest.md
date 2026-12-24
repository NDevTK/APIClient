# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: ffc4323967212518c790d8bbdcd11b17c076c18e
run: https://github.com/NDevTK/APIClient/actions/runs/51639008452 attempt 1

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
seconds: 8
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 7.41s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 12
```
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling libc v0.2.191
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3.31s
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
seconds: 35
```
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2517]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2517],"exit":"code","status":0}
ok    too-long: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-too-long-2503/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2516],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2518]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2518],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2519]}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2520]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2520],"exit":"code","status":0}
ok    another-form: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-form-2503/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2519],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2521]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2521],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2522]}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2523]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2523],"exit":"code","status":0}
ok    a-part: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-a-part-2503/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2522],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2524]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2524],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2525]}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2526]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2526],"exit":"code","status":0}
ok    another-file: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-another-file-2503/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2525],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2527]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2527],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2680]}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2681]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2681],"exit":"code","status":0}
ok    without-end: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-without-end-2503/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2680],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2682]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2682],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2683]}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2684]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2684],"exit":"code","status":0}
ok    ends: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-ends-2503/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2683],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2685]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2685],"exit":"code","status":101}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2686]}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2687]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2687],"exit":"code","status":0}
ok    killed: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-killed-2503/fonts/b.ttf: the font process ended (Code(101))
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2686],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2688]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2688],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2853]}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2854]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2854],"exit":"code","status":0}
ok    silent: /var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/fonts-silent-2503/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2853],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2503,"pids":[2855]}
@ENDED {"role":"fonts","zone_pid":2503,"pids":[2855],"exit":"code","status":0}
ok    the machine: Made { files: 374, read: 374, skipped: 4, fonts: 2610, unread: [], refused: [] }
      Generic { kind: Standard, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(384320) bytes
      Generic { kind: Serif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(384320) bytes
      Generic { kind: SansSerif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(1), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(421692) bytes
      Generic { kind: Monospace, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(2), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(630420) bytes
      Generic { kind: SystemUi, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(7909644) bytes
      Character { character: 1046, language: Str("ru") }: Some(Font { file: File(1), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(421692) bytes
      Character { character: 1576, language: Str("ar") }: Some(Font { file: File(4), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(304356) bytes
      Character { character: 1488, language: Str("he") }: Some(Font { file: File(5), instance: 0, look: Look { weight: 500, width: 5, slant: Upright } }), Some(1142716) bytes
      Character { character: 3585, language: Str("th") }: Some(Font { file: File(6), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(987180) bytes
      Character { character: 2325, language: Str("hi") }: Some(Font { file: File(7), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(279308) bytes
      Character { character: 19968, language: Str("ja") }: Some(Font { file: File(8), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(7232648) bytes
      Character { character: 19968, language: Str("zh-CN") }: Some(Font { file: File(9), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(55327800) bytes
      Character { character: 19968, language: Str("zh-TW") }: Some(Font { file: File(10), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(55353376) bytes
      Character { character: 44032, language: Str("ko") }: Some(Font { file: File(11), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(3180896) bytes
      Character { character: 8704, language: Str("en") }: Some(Font { file: File(12), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(897936) bytes
      Character { character: 128512, language: Str("en") }: Some(Font { file: File(13), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(191891376) bytes
      Character { character: 128512, language: Str("und-Zsye") }: Some(Font { file: File(13), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(191891376) bytes
font_process: every row holds
   Doc-tests apiclient_fonts

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/host-dev/deps/apiclient_fonts-9084963cfc334457)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s
     Running ../../testing/native/font_process.rs (target/host-dev/deps/font_process-7d12dca6f76f47fb)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 4
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.73s
     Running `target/host-dev/examples/hostile_engine`
/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/hostile-engine-2868/victim: replacing existing signature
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
seconds: 115
```
   Compiling renderer-base v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/base)
   Compiling renderer-regexp v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/regexp)
   Compiling renderer-locale v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/locale)
   Compiling renderer-idl v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/idl)
   Compiling renderer-content v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/content)
   Compiling renderer-compile v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/compile)
   Compiling url v0.0.0 (/Users/runner/work/APIClient/APIClient/url)
   Compiling renderer-js v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/js)
   Compiling libc v0.2.192
   Compiling fonts v0.0.0 (/Users/runner/work/APIClient/APIClient/fonts)
   Compiling renderer-dom v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/dom)
   Compiling renderer-css v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/css)
   Compiling renderer-html v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/html)
   Compiling renderer-layout v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/layout)
   Compiling renderer-faces v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/faces)
   Compiling raster v0.0.0 (/Users/runner/work/APIClient/APIClient/raster)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling sha v0.0.0 (/Users/runner/work/APIClient/APIClient/sha)
   Compiling cookies v0.0.0 (/Users/runner/work/APIClient/APIClient/cookies)
   Compiling renderer-web v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/web)
   Compiling renderer-paint v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/paint)
   Compiling serde_core v1.0.230
   Compiling zmij v1.0.23
   Compiling renderer-page v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/page)
   Compiling renderer-string-domain v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/string_domain)
   Compiling serde_json v1.0.157
   Compiling apiclient-renderer v0.0.0 (/Users/runner/work/APIClient/APIClient/host/renderer)
   Compiling apiclient-messages v0.0.0 (/Users/runner/work/APIClient/APIClient/messages)
   Compiling apiclient-compression v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compression)
   Compiling renderer-solver v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer/solver)
   Compiling apiclient-images v0.0.0 (/Users/runner/work/APIClient/APIClient/host/images)
   Compiling memchr v2.8.4
   Compiling itoa v1.0.19
   Compiling apiclient-renderer-process v0.0.0 (/Users/runner/work/APIClient/APIClient/renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 1m 42s
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-2955bab5a6a133d2)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-f344e8f535e6a45c)
unbuilt expression: more steps, [], threw ["SyntaxError: unknown()", "SyntaxError: unknown() a", "SyntaxError: unknown() 0", "SyntaxError: unknown() aa", "SyntaxError: unknown() a0", "SyntaxError: unknown() aaa", "SyntaxError: unknown() aa0", "SyntaxError: unknown() a.", "SyntaxError: unknown() a(", "SyntaxError: unknown() aaaa", "SyntaxError: unknown() aaa0", "TypeError: Cannot read properties of undefined (reading 'apply')", "SyntaxError: unknown() aa.", "SyntaxError: unknown() aa(", "SyntaxError: unknown() aaaaa"]
found  hash-decoded: List([Open { address: Str("http://page.test/hash-decoded.html?q=1#%3Cscript%3Ealert(1)%3C/script%3E"), name: None, referrer: None }])
found  helper-unchecked: List([Open { address: Str("http://page.test/helper-checked.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
found  helper-name: List([Open { address: Str("http://page.test/helper-sources.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
found  helper-hash: List([Open { address: Str("http://page.test/helper-sources.html?q=1#%3Cscript%3Ealert(2)%3C/script%3E"), name: None, referrer: None }])
unbuilt stored-item: more steps, [], threw []
found  name-attribute: List([Open { address: Str("http://page.test/name-attribute.html?q=1#a"), name: Some(Str("go:\"><script>alert(1)</script>")), referrer: None }])
found  name-write: List([Open { address: Str("http://page.test/name-write.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
unbuilt named-eval: [], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-timer: [], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-write: [], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-assign: [], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-called: [], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window.(intermediate value) is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
found  query-decoded: List([Open { address: Str("http://page.test/query-decoded.html?q=%3Cscript%3Ealert(1)%3C/script%3E#a"), name: None, referrer: None }])
unbuilt relay: more steps, ["a `border-style` that is neither `solid` nor `double`", "a picture or what else is replaced"], threw []
unbuilt cookie-same-host: more steps, ["Web IDL: an unknown without an example as a text"], threw ["URIError: URI malformed"]
unbuilt cookie-subdomain: more steps, ["Web IDL: an unknown without an example as a text"], threw ["URIError: URI malformed"]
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
breaks jump: Frame(2)
breaks place: Frame(1)
breaks ahead: Frame(3)
flood gaps: ended behind 571139 messages
flood records: ended behind 852176 messages
renderer_process: every test passed
```
ran:
```
     Running unittests src/main.rs (target/debug/deps/apiclient_renderer_process-2955bab5a6a133d2)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/renderer_process.rs (target/debug/deps/renderer_process-f344e8f535e6a45c)
```

red steps: 0
