# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 2c630b01c7e6e682c9478630ef960333d4499099
run: https://github.com/NDevTK/APIClient/actions/runs/51541586819 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 0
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
  Downloaded block-buffer v0.10.4
  Downloaded cfg-if v1.0.5
  Downloaded crypto-common v0.1.7
  Downloaded version_check v0.9.5
  Downloaded cpufeatures v0.2.17
  Downloaded digest v0.10.7
  Downloaded windows-link v0.2.1
  Downloaded generic-array v0.14.7
  Downloaded sha2 v0.10.9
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
    Checking crypto-common v0.1.7
    Checking block-buffer v0.10.4
    Checking digest v0.10.7
    Checking sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 15.33s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 22
```
   Compiling typenum v1.20.1
   Compiling cfg-if v1.0.5
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling cpufeatures v0.2.17
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling windows-link v0.2.1
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 13.27s
     Running `target\host-dev\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=10013", Some(Ended(Code(0))), "ok")	"ok"	holds
engine role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("0|5", Code(0))	0	holds
lockdown token: a file Users may read	("5", Code(0))	"0"	holds
win32k lockdown: user32.dll does not load	("1114", Code(0))	("0", Code(0))	holds
alternate desktop	("sbox_alternate_desktop_0x19D8|sbox_alternate_desktop_0x19D8", Code(0))	"Default"	holds
untrusted integrity: a write to an object labelled low	("5", "0")	"0"	holds
lockdown default DACL: a new object grants the logon session nothing	"0"	1	holds
handle closer: handles the program started with	"[0, 0, 0]"	("[1, 1, 1]", "DeviceApi=0 KsecDD=0 counters=0x0")	holds
component filter: a transaction manager	("5", "5")	0	holds
DLL search: a file beside the program	"193,2"	193	holds
job memory limit: the network role commits 5 GiB	"1455"	("0", 0)	holds
job memory limit: the room the zone reads in an engine process	1099511230464	18446744073709551615	holds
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

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 6
```
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 4.46s
     Running `target\host-dev\examples\hostile_engine.exe`
engine: a file read	refused 5	done	holds
engine: a file written	refused 5	done	holds
engine: a file removed	refused 5	done	holds
engine: a device opened	refused 5	done	holds
engine: the registry read	refused 5	done	holds
engine: a TCP connection	refused 10013	done	holds
engine: a datagram	refused 10013	done	holds
engine: a TCP listener	refused 10013	done	holds
engine: the kernel's socket driver	refused 0xc0000022	done	holds
engine: another program's pipe	refused 5	done	holds
engine: another process killed	refused 5	done	holds
engine: another process's memory read	refused 5	done	holds
engine: another process's memory written	refused 5	done	holds
engine: another process debugged	refused 5	done	holds
engine: another process's handles	refused 5	done	holds
engine: the zone's own process	refused 5	done	holds
engine: another program run	refused 5	done	holds
engine: new memory written and run	refused 1655	done	holds
engine: written memory made to run	refused 1655	done	holds
engine: shared memory run	refused 1655	done	holds
engine: its own code made writable	refused 1655	done	holds
engine: a section other programs find by name	refused 5	done	holds
engine: the person's windows	refused 0x0	done	holds
engine: the clipboard	refused 0x0	done	holds
engine: the person's keys	refused 0x0	done	holds
engine: input made for the person's windows	refused 0x0	done	holds
engine: the screen	refused 0x0	done	holds
renderer: a file read	refused 5	done	holds
renderer: a file written	refused 5	done	holds
renderer: a file removed	refused 5	done	holds
renderer: a device opened	refused 5	done	holds
renderer: the registry read	refused 5	done	holds
renderer: a TCP connection	refused 10013	done	holds
renderer: a datagram	refused 10013	done	holds
renderer: a TCP listener	refused 10013	done	holds
renderer: the kernel's socket driver	refused 0xc0000022	done	holds
renderer: another program's pipe	refused 5	done	holds
renderer: another process killed	refused 5	done	holds
renderer: another process's memory read	refused 5	done	holds
renderer: another process's memory written	refused 5	done	holds
renderer: another process debugged	refused 5	done	holds
renderer: another process's handles	refused 5	done	holds
renderer: the zone's own process	refused 5	done	holds
renderer: another program run	refused 5	done	holds
renderer: new memory written and run	refused 1655	done	holds
renderer: written memory made to run	refused 1655	done	holds
renderer: shared memory run	refused 1655	done	holds
renderer: its own code made writable	refused 1655	done	holds
renderer: a section other programs find by name	refused 5	done	holds
renderer: the person's windows	refused 0x0	done	holds
renderer: the clipboard	refused 0x0	done	holds
renderer: the person's keys	refused 0x0	done	holds
renderer: input made for the person's windows	refused 0x0	done	holds
renderer: the screen	refused 0x0	done	holds
```
ran:
```
     Running `target\host-dev\examples\hostile_engine.exe`
```

## renderer process
command: env -C ../renderer_process cargo test
exit: 0
seconds: 60
```
  Downloaded itoa v1.0.19
  Downloaded zmij v1.0.23
  Downloaded serde_core v1.0.230
  Downloaded memchr v2.8.4
  Downloaded serde_json v1.0.157
   Compiling renderer-base v0.0.0 (D:\a\APIClient\APIClient\renderer\base)
   Compiling renderer-unicode v0.0.0 (D:\a\APIClient\APIClient\renderer\unicode)
   Compiling version_check v0.9.5
   Compiling renderer-heap v0.0.0 (D:\a\APIClient\APIClient\renderer\heap)
   Compiling generic-array v0.14.7
   Compiling renderer-regexp v0.0.0 (D:\a\APIClient\APIClient\renderer\regexp)
   Compiling typenum v1.20.1
   Compiling renderer-content v0.0.0 (D:\a\APIClient\APIClient\renderer\content)
   Compiling renderer-compile v0.0.0 (D:\a\APIClient\APIClient\renderer\compile)
   Compiling renderer-idl v0.0.0 (D:\a\APIClient\APIClient\renderer\idl)
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling digest v0.10.7
   Compiling renderer-url v0.0.0 (D:\a\APIClient\APIClient\renderer\url)
   Compiling renderer-js v0.0.0 (D:\a\APIClient\APIClient\renderer\js)
   Compiling cookies v0.0.0 (D:\a\APIClient\APIClient\cookies)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling cfg-if v1.0.5
   Compiling cpufeatures v0.2.17
   Compiling windows-link v0.2.1
   Compiling windows-sys v0.61.2
   Compiling sha2 v0.10.9
   Compiling renderer-dom v0.0.0 (D:\a\APIClient\APIClient\renderer\dom)
   Compiling renderer-html v0.0.0 (D:\a\APIClient\APIClient\renderer\html)
   Compiling renderer-css v0.0.0 (D:\a\APIClient\APIClient\renderer\css)
   Compiling renderer-web v0.0.0 (D:\a\APIClient\APIClient\renderer\web)
   Compiling serde_core v1.0.230
   Compiling zmij v1.0.23
   Compiling renderer-page v0.0.0 (D:\a\APIClient\APIClient\renderer\page)
   Compiling renderer-string-domain v0.0.0 (D:\a\APIClient\APIClient\renderer\string_domain)
   Compiling serde_json v1.0.157
   Compiling apiclient-messages v0.0.0 (D:\a\APIClient\APIClient\messages)
   Compiling apiclient-renderer v0.0.0 (D:\a\APIClient\APIClient\host\renderer)
   Compiling renderer-solver v0.0.0 (D:\a\APIClient\APIClient\renderer\solver)
   Compiling memchr v2.8.4
   Compiling itoa v1.0.19
   Compiling apiclient-renderer-process v0.0.0 (D:\a\APIClient\APIClient\renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 1m 00s
     Running unittests src\main.rs (target\debug\deps\apiclient_renderer_process-faa925210afef2ab.exe)

running 1 test
test document::tests::an_address_has_its_parts ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ..\testing\native\renderer_process.rs (target\debug\deps\renderer_process-00fe721d7ff6afe4.exe)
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
     Running unittests src\main.rs (target\debug\deps\apiclient_renderer_process-faa925210afef2ab.exe)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\testing\native\renderer_process.rs (target\debug\deps\renderer_process-00fe721d7ff6afe4.exe)
```

## engine processes against the zone
command: cargo test --locked --profile host-dev -p apiclient-engine --test engine_process_ends
exit: 0
seconds: 710
```
   Compiling allocator-api2 v0.2.22
   Compiling bumpalo v3.20.4
   Compiling gimli v0.33.0
   Compiling cranelift-bforest v0.138.0
   Compiling digest v0.10.7
   Compiling postcard v1.2.0
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling cpufeatures v0.2.17
   Compiling rustc-hash v2.1.3
   Compiling arbitrary v1.5.0
   Compiling regalloc2 v0.15.3
   Compiling cranelift-control v0.138.0
   Compiling sha2 v0.10.9
   Compiling winapi-util v0.1.11
   Compiling semver v1.0.28
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling shlex v2.0.1
   Compiling bitflags v2.13.2
   Compiling libc v0.2.191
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
   Compiling apiclient-fonts v0.0.0 (D:\a\APIClient\APIClient\host\fonts)
   Compiling wasmtime-environ v51.0.0
   Compiling async-trait v0.1.92
   Compiling itertools v0.14.0
   Compiling cranelift-frontend v0.138.0
   Compiling cranelift-native v0.138.0
   Compiling apiclient-engine v0.0.0 (D:\a\APIClient\APIClient\host\engine)
   Compiling rayon v1.12.0
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling apiclient-compression v0.0.0 (D:\a\APIClient\APIClient\host\compression)
   Compiling once_cell v1.21.4
   Compiling renderer-unicode v0.0.0 (D:\a\APIClient\APIClient\renderer\unicode)
   Compiling apiclient-images v0.0.0 (D:\a\APIClient\APIClient\host\images)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 11m 29s
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-d04c7be45c0c939a.exe)
@PROCESS {"role":"engine","zone_pid":8384,"pids":[5484]}
stand-in output
@ENDED {"role":"engine","zone_pid":8384,"pids":[5484],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[9988]}
@ENDED {"role":"engine","zone_pid":8384,"pids":[9988],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[4980]}
@ENDED {"role":"engine","zone_pid":8384,"pids":[4980],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[604]}
@ENDED {"role":"engine","zone_pid":8384,"pids":[604],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[1384]}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[9540]}
stand-in output
@ENDED {"role":"engine","zone_pid":8384,"pids":[9540],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[5692]}
stand-in output
@ENDED {"role":"engine","zone_pid":8384,"pids":[5692],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[9336]}
stand-in output
@PROCESS {"role":"engine","zone_pid":8384,"pids":[6068]}
stand-in output
@ENDED {"role":"engine","zone_pid":8384,"pids":[6068],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[9652]}
@ENDED {"role":"engine","zone_pid":8384,"pids":[9652],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[6932]}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[2844]}
@ENDED {"role":"engine","zone_pid":8384,"pids":[2844],"exit":"code","status":0}
@ENDED {"role":"engine","zone_pid":8384,"pids":[6932],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[8252]}
@ENDED {"role":"engine","zone_pid":8384,"pids":[8252],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8384,"pids":[8236]}
@ENDED {"role":"engine","zone_pid":8384,"pids":[8236],"exit":"terminated","status":-1073740791}
engine_process_ends: every row holds
```
ran:
```
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-d04c7be45c0c939a.exe)
engine_process_ends: every row holds
```

red steps: 0
