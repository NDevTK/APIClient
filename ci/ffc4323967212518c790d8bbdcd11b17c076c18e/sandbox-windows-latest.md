# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: ffc4323967212518c790d8bbdcd11b17c076c18e
run: https://github.com/NDevTK/APIClient/actions/runs/51639008452 attempt 1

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
seconds: 13
```
    Updating crates.io index
 Downloading crates ...
  Downloaded windows-link v0.2.1
  Downloaded windows-sys v0.61.2
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Checking windows-link v0.2.1
    Checking sha v0.0.0 (D:\a\APIClient\APIClient\sha)
    Checking windows-sys v0.61.2
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 11.82s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 22
```
   Compiling windows-link v0.2.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling sha v0.0.0 (D:\a\APIClient\APIClient\sha)
   Compiling windows-sys v0.61.2
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 13.36s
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
alternate desktop	("sbox_alternate_desktop_0x184C|sbox_alternate_desktop_0x184C", Code(0))	"Default"	holds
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
exit: 0
seconds: 59
```
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[8868]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[8868],"exit":"code","status":0}
ok    garbage: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-garbage-2528\fonts\b.ttf: the font process said what is no message: Long { is: 4294967295, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":2528,"pids":[8748],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[6592]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[6592],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[3864]}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[10220]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[10220],"exit":"code","status":0}
ok    too-long: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-too-long-2528\fonts\b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":2528,"pids":[3864],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[2804]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[2804],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[3848]}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[9104]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[9104],"exit":"code","status":0}
ok    another-form: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-form-2528\fonts\b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":2528,"pids":[3848],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[8004]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[8004],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[4252]}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[4268]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[4268],"exit":"code","status":0}
ok    a-part: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-a-part-2528\fonts\b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":2528,"pids":[4252],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[8960]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[8960],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[7268]}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[2184]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[2184],"exit":"code","status":0}
ok    another-file: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-file-2528\fonts\b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":2528,"pids":[7268],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[2440]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[2440],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[1444]}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[6748]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[6748],"exit":"code","status":0}
ok    without-end: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-without-end-2528\fonts\b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":2528,"pids":[1444],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[2040]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[2040],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[1756]}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[9092]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[9092],"exit":"code","status":0}
ok    ends: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-ends-2528\fonts\b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":2528,"pids":[1756],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[7852]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[7852],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[4320]}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[8624]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[8624],"exit":"code","status":0}
ok    silent: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-silent-2528\fonts\b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":2528,"pids":[4320],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":2528,"pids":[1268]}
@ENDED {"role":"fonts","zone_pid":2528,"pids":[1268],"exit":"code","status":0}
ok    the machine: Made { files: 346, read: 346, skipped: 199, fonts: 248, unread: [], refused: [] }
      Generic { kind: Standard, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1177252) bytes
      Generic { kind: Serif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1177252) bytes
      Generic { kind: SansSerif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(1), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1016724) bytes
      Generic { kind: Monospace, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(2), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(453088) bytes
      Generic { kind: SystemUi, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(959752) bytes
      Character { character: 1046, language: Str("ru") }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1177252) bytes
      Character { character: 1576, language: Str("ar") }: Some(Font { file: File(4), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(948860) bytes
      Character { character: 1488, language: Str("he") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(959752) bytes
      Character { character: 3585, language: Str("th") }: Some(Font { file: File(4), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(948860) bytes
      Character { character: 2325, language: Str("hi") }: Some(Font { file: File(5), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1525908) bytes
      Character { character: 19968, language: Str("ja") }: Some(Font { file: File(6), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(13452840) bytes
      Character { character: 19968, language: Str("zh-CN") }: Some(Font { file: File(7), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(19583608) bytes
      Character { character: 19968, language: Str("zh-TW") }: Some(Font { file: File(8), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(21341848) bytes
      Character { character: 44032, language: Str("ko") }: Some(Font { file: File(9), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(13459196) bytes
      Character { character: 8704, language: Str("en") }: Some(Font { file: File(10), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(1574876) bytes
      Character { character: 128512, language: Str("en") }: Some(Font { file: File(11), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(2514056) bytes
      Character { character: 128512, language: Str("und-Zsye") }: Some(Font { file: File(12), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(12450660) bytes
font_process: every row holds
   Doc-tests apiclient_fonts

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_fonts-8b8264852b0b96d8.exe)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s
     Running ..\..\testing\native\font_process.rs (target\host-dev\deps\font_process-0d566cf7e76f2d52.exe)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 5
```
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 4.26s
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
seconds: 153
```
   Compiling renderer-base v0.0.0 (D:\a\APIClient\APIClient\renderer\base)
   Compiling renderer-regexp v0.0.0 (D:\a\APIClient\APIClient\renderer\regexp)
   Compiling renderer-content v0.0.0 (D:\a\APIClient\APIClient\renderer\content)
   Compiling renderer-locale v0.0.0 (D:\a\APIClient\APIClient\renderer\locale)
   Compiling url v0.0.0 (D:\a\APIClient\APIClient\url)
   Compiling renderer-compile v0.0.0 (D:\a\APIClient\APIClient\renderer\compile)
   Compiling sha v0.0.0 (D:\a\APIClient\APIClient\sha)
   Compiling fonts v0.0.0 (D:\a\APIClient\APIClient\fonts)
   Compiling renderer-js v0.0.0 (D:\a\APIClient\APIClient\renderer\js)
   Compiling raster v0.0.0 (D:\a\APIClient\APIClient\raster)
   Compiling renderer-dom v0.0.0 (D:\a\APIClient\APIClient\renderer\dom)
   Compiling renderer-css v0.0.0 (D:\a\APIClient\APIClient\renderer\css)
   Compiling renderer-html v0.0.0 (D:\a\APIClient\APIClient\renderer\html)
   Compiling windows-link v0.2.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling cookies v0.0.0 (D:\a\APIClient\APIClient\cookies)
   Compiling windows-sys v0.61.2
   Compiling renderer-layout v0.0.0 (D:\a\APIClient\APIClient\renderer\layout)
   Compiling renderer-faces v0.0.0 (D:\a\APIClient\APIClient\renderer\faces)
   Compiling renderer-paint v0.0.0 (D:\a\APIClient\APIClient\renderer\paint)
   Compiling renderer-web v0.0.0 (D:\a\APIClient\APIClient\renderer\web)
   Compiling zmij v1.0.23
   Compiling serde_core v1.0.230
   Compiling renderer-string-domain v0.0.0 (D:\a\APIClient\APIClient\renderer\string_domain)
   Compiling renderer-page v0.0.0 (D:\a\APIClient\APIClient\renderer\page)
   Compiling apiclient-renderer v0.0.0 (D:\a\APIClient\APIClient\host\renderer)
   Compiling apiclient-compression v0.0.0 (D:\a\APIClient\APIClient\host\compression)
   Compiling serde_json v1.0.157
   Compiling apiclient-messages v0.0.0 (D:\a\APIClient\APIClient\messages)
   Compiling apiclient-images v0.0.0 (D:\a\APIClient\APIClient\host\images)
   Compiling renderer-solver v0.0.0 (D:\a\APIClient\APIClient\renderer\solver)
   Compiling itoa v1.0.19
   Compiling memchr v2.8.4
   Compiling apiclient-renderer-process v0.0.0 (D:\a\APIClient\APIClient\renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 2m 19s
     Running unittests src\main.rs (target\debug\deps\apiclient_renderer_process-f2bcd8dc409312c8.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ..\testing\native\renderer_process.rs (target\debug\deps\renderer_process-9e4b2708037bfdd4.exe)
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
     Running unittests src\main.rs (target\debug\deps\apiclient_renderer_process-f2bcd8dc409312c8.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\testing\native\renderer_process.rs (target\debug\deps\renderer_process-9e4b2708037bfdd4.exe)
```

red steps: 0
