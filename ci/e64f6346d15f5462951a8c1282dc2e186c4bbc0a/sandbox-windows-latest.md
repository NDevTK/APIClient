# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: e64f6346d15f5462951a8c1282dc2e186c4bbc0a
run: https://github.com/NDevTK/APIClient/actions/runs/51588586988 attempt 1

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

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 17
```
    Updating crates.io index
 Downloading crates ...
  Downloaded cfg-if v1.0.5
  Downloaded crypto-common v0.1.7
  Downloaded cpufeatures v0.2.17
  Downloaded digest v0.10.7
  Downloaded generic-array v0.14.7
  Downloaded block-buffer v0.10.4
  Downloaded windows-link v0.2.1
  Downloaded sha2 v0.10.9
  Downloaded version_check v0.9.5
  Downloaded typenum v1.20.1
  Downloaded windows-sys v0.61.2
   Compiling version_check v0.9.5
    Checking typenum v1.20.1
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling generic-array v0.14.7
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Checking cfg-if v1.0.5
    Checking windows-link v0.2.1
    Checking cpufeatures v0.2.17
    Checking windows-sys v0.61.2
    Checking block-buffer v0.10.4
    Checking crypto-common v0.1.7
    Checking digest v0.10.7
    Checking sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 16.43s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 22
```
   Compiling typenum v1.20.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling cpufeatures v0.2.17
   Compiling cfg-if v1.0.5
   Compiling windows-link v0.2.1
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 13.79s
     Running `target\host-dev\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=10013", Some(Ended(Code(0))), "ok")	"ok"	holds
renderer role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("0|5", Code(0))	0	holds
lockdown token: a file Users may read	("5", Code(0))	"0"	holds
win32k lockdown: user32.dll does not load	("1114", Code(0))	("0", Code(0))	holds
alternate desktop	("sbox_alternate_desktop_0x1204|sbox_alternate_desktop_0x1204", Code(0))	"Default"	holds
untrusted integrity: a write to an object labelled low	("5", "0")	"0"	holds
lockdown default DACL: a new object grants the logon session nothing	"0"	1	holds
handle closer: handles the program started with	"[0, 0, 0]"	("[1, 1, 1]", "DeviceApi=0 KsecDD=0 counters=0x0")	holds
component filter: a transaction manager	("5", "5")	0	holds
DLL search: a file beside the program	"193,2"	193	holds
job memory limit: the network role commits 5 GiB	"1455"	("0", 0)	holds
mitigation: legacy extension points	('1', '1')	'0'	holds
mitigation: fonts not the system's	('1', '1')	'0'	holds
mitigation: images on a remote share	('1', '1')	'0'	holds
mitigation: images labelled low	('1', '1')	'0'	holds
mitigation: images Microsoft did not sign	('1', '1')	'0'	holds
mitigation: file system control calls	('1', '1')	'0'	holds
mitigation: indirect branch prediction	('1', '1')	'0'	holds
mitigation: strict handle checks	('1', '1')	'0'	holds
mitigation: dynamic code	('1', '1')	'0'	holds
AppContainer: a file granted to the network role's package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
low-privilege AppContainer: a file granted to every app package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
```
ran:
```
     Running `target\host-dev\examples\sandbox_probe.exe`
```

## font process
command: cargo test --locked --profile host-dev -p apiclient-fonts --no-fail-fast
exit: 101
seconds: 47
```
@ENDED {"role":"fonts","zone_pid":2848,"pids":[6456],"exit":"code","status":0}
ok    of a collection of 1469832 bytes a font comes with 453088
ok    a file that is written to while it is open is told apart
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[6780]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[6780],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[7288]}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[6216]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[6216],"exit":"code","status":0}
ok    garbage: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-garbage-2848\fonts\b.ttf: the font process said what is no message: Long { is: 4294967295, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":2848,"pids":[7288],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[9320]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[9320],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[8500]}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[1916]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[1916],"exit":"code","status":0}
ok    too-long: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-too-long-2848\fonts\b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":2848,"pids":[8500],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[3384]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[3384],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[7680]}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[3376]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[3376],"exit":"code","status":0}
ok    another-form: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-form-2848\fonts\b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":2848,"pids":[7680],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[9264]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[9264],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[5816]}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[6408]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[6408],"exit":"code","status":0}
ok    a-part: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-a-part-2848\fonts\b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":2848,"pids":[5816],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[3112]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[3112],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[2764]}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[1340]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[1340],"exit":"code","status":0}
ok    another-file: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-file-2848\fonts\b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":2848,"pids":[2764],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[1268]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[1268],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[7692]}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[6148]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[6148],"exit":"code","status":0}
ok    without-end: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-without-end-2848\fonts\b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":2848,"pids":[7692],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[2364]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[2364],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[10088]}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[6868]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[6868],"exit":"code","status":0}
ok    ends: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-ends-2848\fonts\b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":2848,"pids":[10088],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[7436]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[7436],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[7428]}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[7440]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[7440],"exit":"code","status":0}
ok    silent: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-silent-2848\fonts\b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":2848,"pids":[7428],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2848,"pids":[9792]}
@ENDED {"role":"fonts","zone_pid":2848,"pids":[9792],"exit":"code","status":0}
ok    the machine: Made { files: 346, read: 346, skipped: 199, colored: 1, fonts: 247, unread: [], refused: [] }
      Generic { kind: Standard, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1177252) bytes
      Generic { kind: Serif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1177252) bytes
      Generic { kind: SansSerif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(1), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1016724) bytes
      Generic { kind: Monospace, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(2), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(453088) bytes
      Generic { kind: SystemUi, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(959752) bytes
      Character { character: 1046, language: Str("ru") }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1177252) bytes
      Character { character: 1576, language: Str("ar") }: Some(Font { file: File(4), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(948860) bytes
      Character { character: 1488, language: Str("he") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(959752) bytes
@E {"phase":"assert","cond":"panic","at":"fonts\\src\\families.rs:54","reason":"Unicode has no script Meitei_Mayek"}
error: test failed, to rerun pass `-p apiclient-fonts --test font_process`
   Doc-tests apiclient_fonts

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 1 target failed:
    `-p apiclient-fonts --test font_process`
```
ran:
```
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_fonts-50b8752699b77a74.exe)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
     Running ..\..\testing\native\font_process.rs (target\host-dev\deps\font_process-cb03e9625072193f.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```
reasons:
```
125-      Character { character: 1046, language: Str("ru") }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1177252) bytes
126-      Character { character: 1576, language: Str("ar") }: Some(Font { file: File(4), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(948860) bytes
127-      Character { character: 1488, language: Str("he") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(959752) bytes
128:@E {"phase":"assert","cond":"panic","at":"fonts\\src\\families.rs:54","reason":"Unicode has no script Meitei_Mayek"}
129:error: test failed, to rerun pass `-p apiclient-fonts --test font_process`
130-   Doc-tests apiclient_fonts
131-
132-running 0 tests
133-
134-test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
135-
136:error: 1 target failed:
137-    `-p apiclient-fonts --test font_process`
```

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 5
```
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 4.13s
     Running `target\host-dev\examples\hostile_engine.exe`
a file read	refused 5	done	holds
a file written	refused 5	done	holds
a file removed	refused 5	done	holds
a device opened	refused 5	done	holds
the registry read	refused 5	done	holds
a TCP connection	refused 10013	done	holds
a datagram	refused 10013	done	holds
a TCP listener	refused 10013	done	holds
the kernel's socket driver	refused 0xc0000022	done	holds
another program's pipe	refused 5	done	holds
another process killed	refused 5	done	holds
another process's memory read	refused 5	done	holds
another process's memory written	refused 5	done	holds
another process debugged	refused 5	done	holds
another process's handles	refused 5	done	holds
the zone's own process	refused 5	done	holds
another program run	refused 5	done	holds
new memory written and run	refused 1655	done	holds
written memory made to run	refused 1655	done	holds
shared memory run	refused 1655	done	holds
its own code made writable	refused 1655	done	holds
a section other programs find by name	refused 5	done	holds
the person's windows	refused 0x0	done	holds
the clipboard	refused 0x0	done	holds
the person's keys	refused 0x0	done	holds
input made for the person's windows	refused 0x0	done	holds
the screen	refused 0x0	done	holds
```
ran:
```
     Running `target\host-dev\examples\hostile_engine.exe`
```

## renderer process
command: env -C ../renderer_process cargo test
exit: 0
seconds: 103
```
   Compiling renderer-base v0.0.0 (D:\a\APIClient\APIClient\renderer\base)
   Compiling renderer-regexp v0.0.0 (D:\a\APIClient\APIClient\renderer\regexp)
   Compiling generic-array v0.14.7
   Compiling renderer-idl v0.0.0 (D:\a\APIClient\APIClient\renderer\idl)
   Compiling renderer-content v0.0.0 (D:\a\APIClient\APIClient\renderer\content)
   Compiling typenum v1.20.1
   Compiling url v0.0.0 (D:\a\APIClient\APIClient\url)
   Compiling renderer-compile v0.0.0 (D:\a\APIClient\APIClient\renderer\compile)
   Compiling renderer-js v0.0.0 (D:\a\APIClient\APIClient\renderer\js)
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling digest v0.10.7
   Compiling cfg-if v1.0.5
   Compiling windows-link v0.2.1
   Compiling cookies v0.0.0 (D:\a\APIClient\APIClient\cookies)
   Compiling cpufeatures v0.2.17
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling sha2 v0.10.9
   Compiling windows-sys v0.61.2
   Compiling serde_core v1.0.230
   Compiling zmij v1.0.23
   Compiling renderer-string-domain v0.0.0 (D:\a\APIClient\APIClient\renderer\string_domain)
   Compiling renderer-dom v0.0.0 (D:\a\APIClient\APIClient\renderer\dom)
   Compiling renderer-css v0.0.0 (D:\a\APIClient\APIClient\renderer\css)
   Compiling renderer-html v0.0.0 (D:\a\APIClient\APIClient\renderer\html)
   Compiling serde_json v1.0.157
   Compiling renderer-web v0.0.0 (D:\a\APIClient\APIClient\renderer\web)
   Compiling renderer-layout v0.0.0 (D:\a\APIClient\APIClient\renderer\layout)
   Compiling renderer-page v0.0.0 (D:\a\APIClient\APIClient\renderer\page)
   Compiling apiclient-compression v0.0.0 (D:\a\APIClient\APIClient\host\compression)
   Compiling fonts v0.0.0 (D:\a\APIClient\APIClient\fonts)
   Compiling apiclient-messages v0.0.0 (D:\a\APIClient\APIClient\messages)
   Compiling apiclient-renderer v0.0.0 (D:\a\APIClient\APIClient\host\renderer)
   Compiling renderer-faces v0.0.0 (D:\a\APIClient\APIClient\renderer\faces)
   Compiling apiclient-images v0.0.0 (D:\a\APIClient\APIClient\host\images)
   Compiling renderer-solver v0.0.0 (D:\a\APIClient\APIClient\renderer\solver)
   Compiling itoa v1.0.19
   Compiling memchr v2.8.4
   Compiling apiclient-renderer-process v0.0.0 (D:\a\APIClient\APIClient\renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 1m 42s
     Running unittests src\main.rs (target\debug\deps\apiclient_renderer_process-8025234cd4a850c8.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ..\testing\native\renderer_process.rs (target\debug\deps\renderer_process-9a4fc4904767d00b.exe)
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
     Running unittests src\main.rs (target\debug\deps\apiclient_renderer_process-8025234cd4a850c8.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\testing\native\renderer_process.rs (target\debug\deps\renderer_process-9a4fc4904767d00b.exe)
```

red steps: 1
