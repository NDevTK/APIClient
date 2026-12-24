# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 3918b61c5ecaf6aacbd09762e37546862a7f7020
run: https://github.com/NDevTK/APIClient/actions/runs/51575947403 attempt 1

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
seconds: 15
```
    Updating crates.io index
 Downloading crates ...
  Downloaded crypto-common v0.1.7
  Downloaded cfg-if v1.0.5
  Downloaded digest v0.10.7
  Downloaded block-buffer v0.10.4
  Downloaded cpufeatures v0.2.17
  Downloaded version_check v0.9.5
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
    Checking cpufeatures v0.2.17
    Checking windows-link v0.2.1
    Checking cfg-if v1.0.5
    Checking windows-sys v0.61.2
    Checking crypto-common v0.1.7
    Checking block-buffer v0.10.4
    Checking digest v0.10.7
    Checking sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 14.30s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 19
```
   Compiling typenum v1.20.1
   Compiling cfg-if v1.0.5
   Compiling cpufeatures v0.2.17
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling windows-link v0.2.1
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 10.46s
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
alternate desktop	("sbox_alternate_desktop_0x1068|sbox_alternate_desktop_0x1068", Code(0))	"Default"	holds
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

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 5
```
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3.71s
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
seconds: 75
```
   Compiling math v0.0.0 (D:\a\APIClient\APIClient\math)
   Compiling renderer-heap v0.0.0 (D:\a\APIClient\APIClient\renderer\heap)
   Compiling version_check v0.9.5
   Compiling renderer-base v0.0.0 (D:\a\APIClient\APIClient\renderer\base)
   Compiling renderer-regexp v0.0.0 (D:\a\APIClient\APIClient\renderer\regexp)
   Compiling generic-array v0.14.7
   Compiling renderer-content v0.0.0 (D:\a\APIClient\APIClient\renderer\content)
   Compiling typenum v1.20.1
   Compiling renderer-compile v0.0.0 (D:\a\APIClient\APIClient\renderer\compile)
   Compiling renderer-idl v0.0.0 (D:\a\APIClient\APIClient\renderer\idl)
   Compiling renderer-js v0.0.0 (D:\a\APIClient\APIClient\renderer\js)
   Compiling block-buffer v0.10.4
   Compiling crypto-common v0.1.7
   Compiling url v0.0.0 (D:\a\APIClient\APIClient\url)
   Compiling digest v0.10.7
   Compiling cookies v0.0.0 (D:\a\APIClient\APIClient\cookies)
   Compiling cfg-if v1.0.5
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling windows-link v0.2.1
   Compiling cpufeatures v0.2.17
   Compiling sha2 v0.10.9
   Compiling windows-sys v0.61.2
   Compiling renderer-dom v0.0.0 (D:\a\APIClient\APIClient\renderer\dom)
   Compiling renderer-html v0.0.0 (D:\a\APIClient\APIClient\renderer\html)
   Compiling renderer-css v0.0.0 (D:\a\APIClient\APIClient\renderer\css)
   Compiling serde_core v1.0.230
   Compiling zmij v1.0.23
   Compiling renderer-string-domain v0.0.0 (D:\a\APIClient\APIClient\renderer\string_domain)
   Compiling renderer-web v0.0.0 (D:\a\APIClient\APIClient\renderer\web)
   Compiling serde_json v1.0.157
   Compiling apiclient-compression v0.0.0 (D:\a\APIClient\APIClient\host\compression)
   Compiling renderer-page v0.0.0 (D:\a\APIClient\APIClient\renderer\page)
   Compiling apiclient-messages v0.0.0 (D:\a\APIClient\APIClient\messages)
   Compiling apiclient-renderer v0.0.0 (D:\a\APIClient\APIClient\host\renderer)
   Compiling renderer-solver v0.0.0 (D:\a\APIClient\APIClient\renderer\solver)
   Compiling apiclient-images v0.0.0 (D:\a\APIClient\APIClient\host\images)
   Compiling itoa v1.0.19
   Compiling memchr v2.8.4
   Compiling apiclient-renderer-process v0.0.0 (D:\a\APIClient\APIClient\renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 1m 13s
     Running unittests src\main.rs (target\debug\deps\apiclient_renderer_process-255b3b0e46a816f3.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ..\testing\native\renderer_process.rs (target\debug\deps\renderer_process-baa981c2196aa6d0.exe)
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
     Running unittests src\main.rs (target\debug\deps\apiclient_renderer_process-255b3b0e46a816f3.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\testing\native\renderer_process.rs (target\debug\deps\renderer_process-baa981c2196aa6d0.exe)
```

## engine processes against the zone
command: cargo test --locked --profile host-dev -p apiclient-engine --test engine_process_ends
exit: 101
seconds: 5
```
  Downloaded base64 v0.22.1
  Downloaded base64 v0.23.1
  Downloaded aes v0.9.4
  Downloaded polyval v0.7.3
  Downloaded aes-gcm v0.11.1
  Downloaded p256 v0.14.0
  Downloaded ref-cast-impl v1.0.27
  Downloaded ctr v0.10.1
  Downloaded ff v0.14.0
  Downloaded primefield v0.14.0
  Downloaded signature v3.0.0
  Downloaded cpufeatures v0.3.1
  Downloaded poly1305 v0.9.1
  Downloaded windows-targets v0.52.6
  Downloaded chacha20 v0.10.2
  Downloaded hkdf v0.13.0
  Downloaded hmac v0.13.0
  Downloaded sha2 v0.11.3
  Downloaded dpi v0.1.2
  Downloaded cursor-icon v1.2.0
  Downloaded digest v0.11.3
  Downloaded quote v1.0.47
  Downloaded zerofrom v0.1.8
  Downloaded zerofrom-derive v0.1.8
  Downloaded block-buffer v0.12.1
  Downloaded cfg_aliases v0.2.2
  Downloaded wnaf v0.14.1
  Downloaded primeorder v0.14.0
  Downloaded stable_deref_trait v1.2.1
  Downloaded yoke-derive v0.8.4
  Downloaded universal-hash v0.6.1
  Downloaded sfv v0.16.1
  Downloaded rfc6979 v0.6.0
  Downloaded cpubits v0.1.1
  Downloaded inout v0.2.6
  Downloaded equivalent v1.0.3
  Downloaded smol_str v0.2.2
  Downloaded crypto-common v0.2.2
  Downloaded ghash v0.6.0
  Downloaded pin-project-lite v0.2.18
  Downloaded sec1 v0.8.1
  Downloaded subtle v2.6.1
  Downloaded synstructure v0.14.0
  Downloaded unicode-ident v1.0.27
  Downloaded zeroize v1.9.2
  Downloaded cipher v0.5.2
  Downloaded ctutils v0.4.8
  Downloaded group v0.14.0
  Downloaded rand_core v0.10.1
  Downloaded raw-window-handle v0.6.2
  Downloaded tracing-core v0.1.36
  Downloaded yoke v0.8.4
  Downloaded cmov v0.5.4
  Downloaded ecdsa v0.17.0
  Downloaded elliptic-curve v0.14.3
  Downloaded hybrid-array v0.4.15
  Downloaded num-traits v0.2.19
  Downloaded p384 v0.14.0
  Downloaded serde_core v1.0.229
  Downloaded softbuffer v0.4.8
  Downloaded const-oid v0.10.3
  Downloaded getrandom v0.4.3
  Downloaded proc-macro2 v1.0.107
  Downloaded serde v1.0.229
  Downloaded chacha20poly1305 v0.11.0
  Downloaded memchr v2.8.3
  Downloaded der v0.8.3
  Downloaded p521 v0.14.0
  Downloaded indexmap v2.14.2
  Downloaded serde_json v1.0.154
  Downloaded unicode-segmentation v1.13.3
  Downloaded hashbrown v0.17.2
  Downloaded crypto-bigint v0.7.11
  Downloaded syn v3.0.10
  Downloaded tracing v0.1.44
  Downloaded libc v0.2.191
  Downloaded winit v0.30.12
  Downloaded windows_x86_64_msvc v0.52.6
  Downloaded windows-sys v0.52.0
error: package ID specification `apiclient-engine` did not match any packages
```
reasons:
```
83-  Downloaded winit v0.30.12
84-  Downloaded windows_x86_64_msvc v0.52.6
85-  Downloaded windows-sys v0.52.0
86:error: package ID specification `apiclient-engine` did not match any packages
```

red steps: 1
