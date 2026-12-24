# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: d4158ab440e71abffe80a1536773ba8aae05b7d6
run: https://github.com/NDevTK/APIClient/actions/runs/51587640558 attempt 1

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
exit: 101
seconds: 16
```
    Updating crates.io index
 Downloading crates ...
  Downloaded sha2 v0.10.9
  Downloaded block-buffer v0.10.4
  Downloaded cfg-if v1.0.5
  Downloaded generic-array v0.14.7
  Downloaded cpufeatures v0.2.17
  Downloaded typenum v1.20.1
  Downloaded crypto-common v0.1.7
  Downloaded digest v0.10.7
  Downloaded windows-link v0.2.1
  Downloaded version_check v0.9.5
  Downloaded windows-sys v0.61.2
   Compiling version_check v0.9.5
    Checking typenum v1.20.1
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling generic-array v0.14.7
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Checking windows-link v0.2.1
    Checking cpufeatures v0.2.17
    Checking cfg-if v1.0.5
    Checking windows-sys v0.61.2
    Checking block-buffer v0.10.4
    Checking crypto-common v0.1.7
    Checking digest v0.10.7
    Checking sha2 v0.10.9
error[E0004]: non-exhaustive patterns: `apiclient_sandbox::Role::Fonts` not covered
    --> sandbox\..\..\testing\native\sandbox_probe.rs:1459:51
     |
1459 |         let read: Vec<std::path::PathBuf> = match role {
     |                                                   ^^^^ pattern `apiclient_sandbox::Role::Fonts` not covered
     |
note: `apiclient_sandbox::Role` defined here
    --> sandbox\src\lib.rs:47:1
     |
  47 | pub enum Role {
     | ^^^^^^^^^^^^^
...
  54 |     Fonts,
     |     ----- not covered
     = note: the matched value is of type `apiclient_sandbox::Role`
help: ensure that all possible cases are being handled by adding a match arm with a wildcard pattern or an explicit pattern as shown
     |
1461 ~             Role::Renderer => Vec::new(),
1462 ~             apiclient_sandbox::Role::Fonts => todo!(),
     |

For more information about this error, try `rustc --explain E0004`.
error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
reasons:
```
24-    Checking crypto-common v0.1.7
25-    Checking digest v0.10.7
26-    Checking sha2 v0.10.9
27:error[E0004]: non-exhaustive patterns: `apiclient_sandbox::Role::Fonts` not covered
28-    --> sandbox\..\..\testing\native\sandbox_probe.rs:1459:51
29-     |
30-1459 |         let read: Vec<std::path::PathBuf> = match role {
31-     |                                                   ^^^^ pattern `apiclient_sandbox::Role::Fonts` not covered
32-     |
33-note: `apiclient_sandbox::Role` defined here
34-    --> sandbox\src\lib.rs:47:1
35-     |
36-  47 | pub enum Role {
37-     | ^^^^^^^^^^^^^
38-...
39-  54 |     Fonts,
40-     |     ----- not covered
41-     = note: the matched value is of type `apiclient_sandbox::Role`
42-help: ensure that all possible cases are being handled by adding a match arm with a wildcard pattern or an explicit pattern as shown
43-     |
44-1461 ~             Role::Renderer => Vec::new(),
45-1462 ~             apiclient_sandbox::Role::Fonts => todo!(),
46-     |
47-
48-For more information about this error, try `rustc --explain E0004`.
49:error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 1 previous error
50-warning: build failed, waiting for other jobs to finish...
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 101
seconds: 10
```
   Compiling typenum v1.20.1
   Compiling cfg-if v1.0.5
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling windows-link v0.2.1
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling cpufeatures v0.2.17
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
error[E0004]: non-exhaustive patterns: `Role::Fonts` not covered
    --> sandbox\..\..\testing\native\sandbox_probe.rs:1459:51
     |
1459 |         let read: Vec<std::path::PathBuf> = match role {
     |                                                   ^^^^ pattern `Role::Fonts` not covered
     |
note: `Role` defined here
    --> sandbox\src\lib.rs:47:1
     |
  47 | pub enum Role {
     | ^^^^^^^^^^^^^
...
  54 |     Fonts,
     |     ----- not covered
     = note: the matched value is of type `Role`
help: ensure that all possible cases are being handled by adding a match arm with a wildcard pattern or an explicit pattern as shown
     |
1461 ~             Role::Renderer => Vec::new(),
1462 ~             Role::Fonts => todo!(),
     |

For more information about this error, try `rustc --explain E0004`.
error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 1 previous error
```
reasons:
```
10-   Compiling block-buffer v0.10.4
11-   Compiling digest v0.10.7
12-   Compiling sha2 v0.10.9
13:error[E0004]: non-exhaustive patterns: `Role::Fonts` not covered
14-    --> sandbox\..\..\testing\native\sandbox_probe.rs:1459:51
15-     |
16-1459 |         let read: Vec<std::path::PathBuf> = match role {
17-     |                                                   ^^^^ pattern `Role::Fonts` not covered
18-     |
19-note: `Role` defined here
20-    --> sandbox\src\lib.rs:47:1
21-     |
22-  47 | pub enum Role {
23-     | ^^^^^^^^^^^^^
24-...
25-  54 |     Fonts,
26-     |     ----- not covered
27-     = note: the matched value is of type `Role`
28-help: ensure that all possible cases are being handled by adding a match arm with a wildcard pattern or an explicit pattern as shown
29-     |
30-1461 ~             Role::Renderer => Vec::new(),
31-1462 ~             Role::Fonts => todo!(),
32-     |
33-
34-For more information about this error, try `rustc --explain E0004`.
35:error: could not compile `apiclient-sandbox` (example "sandbox_probe") due to 1 previous error
```

## font process
command: cargo test --locked --profile host-dev -p apiclient-fonts --no-fail-fast
exit: 0
seconds: 37
```
@ENDED {"role":"fonts","zone_pid":9140,"pids":[8256],"exit":"code","status":13}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[8844],"exit":"code","status":13}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[9196],"exit":"code","status":13}
ok    the font process reads what it is handed and opens nothing
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[4736]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[4736],"exit":"code","status":0}
ok    a table answers, and counts the file that is no font
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[7632]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[7632],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[2200]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[2200],"exit":"code","status":0}
ok    what is in a file is kept, and a damaged list is made anew
ok    a font whose file has changed answers nothing, and one that was named stays
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[3332]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[3332],"exit":"code","status":0}
ok    of a collection of 1469832 bytes a font comes with 453088
ok    a file that is written to while it is open is told apart
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[6796]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[6796],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[8604]}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[3664]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[3664],"exit":"code","status":0}
ok    garbage: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-garbage-9140\fonts\b.ttf: the font process said what is no message: Long { is: 4294967295, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":9140,"pids":[8604],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[5576]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[5576],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[8328]}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[6292]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[6292],"exit":"code","status":0}
ok    too-long: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-too-long-9140\fonts\b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":9140,"pids":[8328],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[9728]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[9728],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[8324]}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[8412]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[8412],"exit":"code","status":0}
ok    another-form: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-form-9140\fonts\b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":9140,"pids":[8324],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[8684]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[8684],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[9900]}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[3416]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[3416],"exit":"code","status":0}
ok    a-part: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-a-part-9140\fonts\b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":9140,"pids":[9900],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[8744]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[8744],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[8240]}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[8472]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[8472],"exit":"code","status":0}
ok    another-file: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-file-9140\fonts\b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":9140,"pids":[8240],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[9920]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[9920],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[1756]}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[6960]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[6960],"exit":"code","status":0}
ok    without-end: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-without-end-9140\fonts\b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":9140,"pids":[1756],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[2788]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[2788],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[1056]}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[7432]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[7432],"exit":"code","status":0}
ok    ends: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-ends-9140\fonts\b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":9140,"pids":[1056],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[8624]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[8624],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[1384]}
@PROCESS {"role":"fonts","zone_pid":9140,"pids":[6252]}
@ENDED {"role":"fonts","zone_pid":9140,"pids":[6252],"exit":"code","status":0}
ok    silent: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-silent-9140\fonts\b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":9140,"pids":[1384],"exit":"code","status":0}
font_process: every row holds
   Doc-tests apiclient_fonts

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src\lib.rs (target\host-dev\deps\apiclient_fonts-50b8752699b77a74.exe)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
     Running ..\..\testing\native\font_process.rs (target\host-dev\deps\font_process-cb03e9625072193f.exe)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 4
```
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3.06s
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
seconds: 77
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
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling cfg-if v1.0.5
   Compiling windows-link v0.2.1
   Compiling cookies v0.0.0 (D:\a\APIClient\APIClient\cookies)
   Compiling cpufeatures v0.2.17
   Compiling sha2 v0.10.9
   Compiling windows-sys v0.61.2
   Compiling zmij v1.0.23
   Compiling serde_core v1.0.230
   Compiling renderer-string-domain v0.0.0 (D:\a\APIClient\APIClient\renderer\string_domain)
   Compiling renderer-dom v0.0.0 (D:\a\APIClient\APIClient\renderer\dom)
   Compiling renderer-css v0.0.0 (D:\a\APIClient\APIClient\renderer\css)
   Compiling renderer-html v0.0.0 (D:\a\APIClient\APIClient\renderer\html)
   Compiling apiclient-renderer v0.0.0 (D:\a\APIClient\APIClient\host\renderer)
   Compiling fonts v0.0.0 (D:\a\APIClient\APIClient\fonts)
   Compiling renderer-web v0.0.0 (D:\a\APIClient\APIClient\renderer\web)
   Compiling renderer-layout v0.0.0 (D:\a\APIClient\APIClient\renderer\layout)
   Compiling renderer-page v0.0.0 (D:\a\APIClient\APIClient\renderer\page)
   Compiling apiclient-compression v0.0.0 (D:\a\APIClient\APIClient\host\compression)
   Compiling serde_json v1.0.157
   Compiling apiclient-messages v0.0.0 (D:\a\APIClient\APIClient\messages)
   Compiling apiclient-images v0.0.0 (D:\a\APIClient\APIClient\host\images)
   Compiling renderer-solver v0.0.0 (D:\a\APIClient\APIClient\renderer\solver)
   Compiling renderer-faces v0.0.0 (D:\a\APIClient\APIClient\renderer\faces)
   Compiling memchr v2.8.4
   Compiling itoa v1.0.19
   Compiling apiclient-renderer-process v0.0.0 (D:\a\APIClient\APIClient\renderer_process)
    Finished `test` profile [optimized + debuginfo] target(s) in 1m 15s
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

red steps: 2
