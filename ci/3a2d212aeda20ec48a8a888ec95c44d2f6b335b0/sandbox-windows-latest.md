# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 3a2d212aeda20ec48a8a888ec95c44d2f6b335b0
run: https://github.com/NDevTK/APIClient/actions/runs/52461906425 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 1
```
rustc 1.101.0 (4fe83d837 2026-12-22)
binary: rustc
commit-hash: 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25
commit-date: 2026-12-22
host: x86_64-pc-windows-msvc
release: 1.101.0
LLVM version: 23.1.8
```

## clippy (probe)
command: cargo clippy --locked -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 11
```
    Updating crates.io index
 Downloading crates ...
  Downloaded windows-link v0.2.1
  Downloaded windows-sys v0.61.2
    Checking windows-link v0.2.1
    Checking crypto v0.0.0 (D:\a\APIClient\APIClient\crypto)
    Checking apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
    Checking windows-sys v0.61.2
    Checking apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `dev` profile [optimized] target(s) in 9.49s
```

## windows
command: env cargo test --locked -p apiclient-window --test system
exit: 0
seconds: 18
```
 Downloading crates ...
  Downloaded dpi v0.1.2
  Downloaded tracing-core v0.1.36
  Downloaded bitflags v2.13.2
  Downloaded cursor-icon v1.2.0
  Downloaded cfg_aliases v0.2.2
  Downloaded smol_str v0.2.2
  Downloaded windows-targets v0.52.6
  Downloaded pin-project-lite v0.2.18
  Downloaded raw-window-handle v0.6.2
  Downloaded serde v1.0.229
  Downloaded softbuffer v0.4.8
  Downloaded serde_core v1.0.229
  Downloaded unicode-segmentation v1.13.3
  Downloaded tracing v0.1.44
  Downloaded winit v0.30.12
  Downloaded windows_x86_64_msvc v0.52.6
  Downloaded windows-sys v0.52.0
   Compiling windows_x86_64_msvc v0.52.6
   Compiling cfg_aliases v0.2.2
   Compiling tracing-core v0.1.36
   Compiling pin-project-lite v0.2.18
   Compiling winit v0.30.12
   Compiling windows-link v0.2.1
   Compiling raw-window-handle v0.6.2
   Compiling windows-sys v0.61.2
   Compiling tracing v0.1.44
   Compiling bitflags v2.13.2
   Compiling smol_str v0.2.2
   Compiling cursor-icon v1.2.0
   Compiling unicode-segmentation v1.13.3
   Compiling dpi v0.1.2
   Compiling windows-targets v0.52.6
   Compiling windows-sys v0.52.0
   Compiling softbuffer v0.4.8
   Compiling apiclient-window v0.0.0 (D:\a\APIClient\APIClient\host\window)
    Finished `test` profile [optimized] target(s) in 13.21s
     Running tests\system.rs (target\debug\build\apiclient-window/81602bf43431251c\out\system-81602bf43431251c.exe)
A is drawn
B is open
B is drawn
a key in B
a key in A
B is drawn after A closed
a key in B
B stands where it is told to
two windows in the system's loop: ok
```
ran:
```
     Running tests\system.rs (target\debug\build\apiclient-window/81602bf43431251c\out\system-81602bf43431251c.exe)
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 24
```
   Compiling windows-sys v0.61.2
   Compiling crypto v0.0.0 (D:\a\APIClient\APIClient\crypto)
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `dev` profile [optimized] target(s) in 11.65s
     Running `target\debug\examples\sandbox_probe.exe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
pump: who is always due hears its peers	Some(Some(Peer(0, Bytes([104, 101, 108, 108, 111]))))	Some(Some(Due))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: the terminal that the host writes to is not read	Some(10)	Some(11)	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=10013", Some(Ended(Code(0))), "ok")	"ok"	holds
renderer role sealed: exec	Terminated(-1073741790)	Code(0)	holds
network role sealed: exec	Terminated(-1073741790)	Code(0)	holds
restricted token: a file only the user may read	("0|5", Code(0))	0	holds
lockdown token: a file Users may read	("5", Code(0))	"0"	holds
win32k lockdown: user32.dll does not load	("1114", Code(0))	("0", Code(0))	holds
alternate desktop	("sbox_alternate_desktop_0x19B8|sbox_alternate_desktop_0x19B8", Code(0))	"Default"	holds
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
     Running `target\debug\examples\sandbox_probe.exe`
```

## font process
command: cargo test --locked -p apiclient-fonts --no-fail-fast
exit: 0
seconds: 47
```
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[4972]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[4972],"exit":"code","status":0}
ok    garbage: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-garbage-1804\fonts\b.ttf: the font process said what is no message: Long { is: 4294967295, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":1804,"pids":[6884],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[4952]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[4952],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[5024]}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[6744]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[6744],"exit":"code","status":0}
ok    too-long: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-too-long-1804\fonts\b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":1804,"pids":[5024],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[672]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[672],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[6412]}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[1492]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[1492],"exit":"code","status":0}
ok    another-form: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-form-1804\fonts\b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":1804,"pids":[6412],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[6640]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[6640],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[7508]}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[4468]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[4468],"exit":"code","status":0}
ok    a-part: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-a-part-1804\fonts\b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":1804,"pids":[7508],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[6888]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[6888],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[888]}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[6564]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[6564],"exit":"code","status":0}
ok    another-file: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-another-file-1804\fonts\b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":1804,"pids":[888],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[4768]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[4768],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[6004]}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[4348]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[4348],"exit":"code","status":0}
ok    without-end: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-without-end-1804\fonts\b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":1804,"pids":[6004],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[3116]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[3116],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[1000]}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[3432]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[3432],"exit":"code","status":0}
ok    ends: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-ends-1804\fonts\b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":1804,"pids":[1000],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[7464]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[7464],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[7400]}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[8724]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[8724],"exit":"code","status":0}
ok    silent: C:\Users\RUNNER~1\AppData\Local\Temp\fonts-silent-1804\fonts\b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":1804,"pids":[7400],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":1804,"pids":[6680]}
@ENDED {"role":"fonts","zone_pid":1804,"pids":[6680],"exit":"code","status":0}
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
     Running unittests src\lib.rs (target\debug\build\apiclient-fonts/22ad6090757cf1de\out\apiclient_fonts-22ad6090757cf1de.exe)
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.55s
     Running ..\..\testing\native\font_process.rs (target\debug\build\apiclient-fonts/60e8089a04564f63\out\font_process-60e8089a04564f63.exe)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## cookie process
command: cargo test --locked -p apiclient-cookies --no-fail-fast
exit: 0
seconds: 15
```
[host] @COOKIES the saved cookies were not read, as they are of another form: C:\Users\RUNNER~1\AppData\Local\Temp\cookies-8604-file\Cookies (not opened 1)
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[9032]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[9032],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[1312]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[1312],"exit":"code","status":0}
ok    a file of another form is put aside
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[8388]}
[host] @COOKIES the saved cookies were not read, as they are not sealed with the key that is there: C:\Users\RUNNER~1\AppData\Local\Temp\cookies-8604-file\Cookies (not opened 2)
ok    so is one that was changed: the saved cookies were not read, as they are not sealed with the key that is there: C:\Users\RUNNER~1\AppData\Local\Temp\cookies-8604-file\Cookies (not opened 2)
@ENDED {"role":"cookies","zone_pid":8604,"pids":[8388],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[1052]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[1052],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[6128]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[6128],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[1584]}
ok    ends: the others keep theirs, after 12.0667ms
@ENDED {"role":"cookies","zone_pid":8604,"pids":[1584],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[5356]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[5356],"exit":"code","status":101}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[5088]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[5088],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[3512]}
ok    garbage: the others keep theirs, after 12.0631ms
@ENDED {"role":"cookies","zone_pid":8604,"pids":[3512],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[7240]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[7240],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[8868]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[8868],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[5040]}
ok    another-answer: the others keep theirs, after 13.942ms
@ENDED {"role":"cookies","zone_pid":8604,"pids":[5040],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[8216]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[8216],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[7640]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[7640],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[3292]}
ok    line-end: the others keep theirs, after 12.0548ms
@ENDED {"role":"cookies","zone_pid":8604,"pids":[3292],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[2264]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[2264],"exit":"killed"}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[672]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[672],"exit":"killed"}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[1492]}
ok    silent: the others keep theirs, after 4.2348981s
@ENDED {"role":"cookies","zone_pid":8604,"pids":[1492],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[6412]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[6412],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[5672]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[5672],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[9048]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[9048],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[3900]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[3900],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[9112]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[9112],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[6996]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[6996],"exit":"code","status":3}
[host] @COOKIES evil.test has no cookies until the browser is started again: the cookie process ended (Code(3)), 3 times over what it set
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[7968]}
ok    a hostile site: 7 processes, evil.test has no cookies until the browser is started again: the cookie process ended (Code(3)), 3 times over what it set
@ENDED {"role":"cookies","zone_pid":8604,"pids":[7968],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[1436]}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[1436],"exit":"code","status":0}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[6420],"exit":"code","status":3}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[4712],"exit":"code","status":3}
@ENDED {"role":"cookies","zone_pid":8604,"pids":[1820],"exit":"code","status":3}
[host] @COOKIES the saved cookies were not read, as the cookie process ended (Code(3)): C:\Users\RUNNER~1\AppData\Local\Temp\cookies-8604-begins\Cookies (not opened 1)
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[2484]}
ok    a file that ends each process: ["the saved cookies were not read, as the cookie process ended (Code(3)): C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\cookies-8604-begins\\Cookies (not opened 1)"]
@ENDED {"role":"cookies","zone_pid":8604,"pids":[2484],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":8604,"pids":[9000]}
      a question: half 67.4µs, 95 of 100 95.8µs, 99 of 100 121µs
      900 cookies: sealed within 2.0481ms, written in 745.4µs
@ENDED {"role":"cookies","zone_pid":8604,"pids":[9000],"exit":"code","status":0}
   Doc-tests apiclient_cookies

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src\lib.rs (target\debug\build\apiclient-cookies/25bdc7273ca07a5e\out\apiclient_cookies-25bdc7273ca07a5e.exe)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\..\testing\native\cookie_process.rs (target\debug\build\apiclient-cookies/727da8a220a65aeb\out\cookie_process-727da8a220a65aeb.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 0
seconds: 11
```
test curve25519::curve25519::tests::public_from_private_is_the_ladder_on_the_base_point ... ok
test curve25519::ed25519::tests::a_key_off_the_curve_is_refused ... ok
test curve25519::ed25519::tests::a_scalar_past_the_order_is_refused ... ok
test curve25519::ed25519::tests::rfc_8032 ... ok
test curve25519::ed25519::tests::scalars ... ok
test digest::tests::a_hash_goes_on_from_its_state ... ok
test digest::tests::sizes_and_abc ... ok
test digest::tests::the_portable_compressions_give_the_standard_s_digests ... ok
test curve25519::ed25519::tests::a_changed_signature_key_or_message_is_refused ... ok
test ec::ec_test::malformed_points_are_refused ... ok
test curve25519::curve25519::tests::iterated ... ok
test bn::bn_test::mod_exp_test_vectors ... ok
test ec::ec_test::ecdh ... ok
test file_test::tests::instructions_and_repeated_keys ... ok
test hkdf::tests::output_too_large ... ok
test hkdf::tests::test_vectors ... ok
test hmac::tests::rfc4231_vectors ... ok
test hmac::tests::test_vectors ... ok
test hmac::tests::update_after_final - should panic ... ok
test internal::tests::constant_time_primitives ... ok
test keccak::tests::keccak_test_vectors ... ok
test keccak::tests::multi_pass ... ok
test keccak::tests::sha3_squeezes_once - should panic ... ok
test mem::tests::crypto_memcmp_compares_every_byte ... ok
test mldsa::tests::hint_bit_unpack_refuses_malformed_hints ... ok
test mldsa::tests::ntt_roots_table ... ok
test mldsa::tests::ntt_round_trip ... ok
test mldsa::tests::public_key_from_seed_matches_keygen_vectors ... ok
test mlkem::tests::basic768 ... ok
test mlkem::tests::compress_and_decompress_round ... ok
test mlkem::tests::implicit_rejection ... ok
test poly1305::poly1305_test::implementations_agree ... ok
test poly1305::poly1305_test::test_vectors ... ok
test rsa::rsa_test::a_generation_without_primes_ends ... ok
test rsa::rsa_test::an_operation_goes_on_from_its_words ... ok
test rsa::rsa_test::asn1_negative_modulus ... ok
test rsa::rsa_test::bad_exponent ... ok
test rsa::rsa_test::encrypt_round_trip ... ok
test rsa::rsa_test::key_limits ... ok
test ecdsa::ecdsa_test::verify_vectors ... ok
test rsa::rsa_test::keys_that_do_not_hold_are_refused ... ok
test rsa::rsa_test::oaep_known_answers_and_round_trips ... ok
test rsa::rsa_test::test_decrypt ... ok
test rsa::rsa_test::verify ... ok
test rsa::rsa_test::keys_are_generated ... ok
test sha::tests::hardware_paths_agree_with_nohw ... ok
test sha::tests::sha1_transform_is_one_compression ... ok
test sha::tests::split_updates_agree ... ok
test vectors::boringssl_ed25519 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test sha::tests::digest_test_vectors ... ok
test vectors::boringssl_keccak_tests ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::boringssl_mlkem768 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::boringssl_mlkem768_iterate ... ignored, BoringSSL runs it only in optimized builds; testing/net_stack_vectors.sh runs it in release
test vectors::cavp_sha ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_aes_cbc ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_aes_gcm ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_chacha20_poly1305 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_ecdh ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_ecdsa ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_ed25519 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_hkdf ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_hmac ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_mlkem768 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_mlkem768_encaps ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_mlkem768_keygen_seed ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_mlkem768_semi_expanded_decaps ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_rsa_oaep ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_rsa_pkcs1_sign ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test vectors::wycheproof_x25519 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
test ecdsa::ecdsa_test::sign_vectors ... ok
test ec::ec_test::scalar_base_mult ... ok

test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.04s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src\lib.rs (target\debug\build\crypto/ab2bf5b34e833109\out\crypto-ab2bf5b34e833109.exe)
test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.04s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 4
```
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `dev` profile [optimized] target(s) in 2.50s
     Running `target\debug\examples\hostile_engine.exe`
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
     Running `target\debug\examples\hostile_engine.exe`
```

## read-only memory
command: cargo run --locked -p apiclient-sandbox --example read_only_memory
exit: 0
seconds: 1
```
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `dev` profile [optimized] target(s) in 0.56s
     Running `target\debug\examples\read_only_memory.exe`
it is read as it was written	true
a write to what it reads	 Terminated(-1073741819)	alone: exit code: 0xc0000005	writable: done	holds
what it reads made writable	refused 87 Code(0)	alone: refused 87	writable: done	holds
a view of it for writing	refused 5 Code(0)	alone: refused 5	writable: done	holds
a handle of it that may write	refused 5 Code(0)	alone: refused 5	writable: done	holds
whoever may use it written anew	refused 5 Code(0)	alone: refused 5	writable: done	holds
```
ran:
```
     Running `target\debug\examples\read_only_memory.exe`
```

## renderer process
command: bash -c cargo build --locked -p apiclient-host -p apiclient-net-process \
  && cargo test --locked -p apiclient-renderer-process
exit: 0
seconds: 388
```
test images::tests::a_picture_is_turned_as_its_file_says ... ok
test layers::tests::a_group_with_a_frame_is_as_many_layers ... ok
test layers::tests::what_is_too_much_for_the_window_is_drawn_into_one_picture ... ok
test layers::tests::what_scrolls_and_what_turns_have_layers_of_their_own ... ok
test layers::tests::what_stands_still_is_a_layer_of_its_own ... ok
test sockets::tests::a_long_message_waits_for_room ... ok
test images::tests::a_file_that_was_made_has_its_pixels ... ok
test vectors::tests::a_drawing_stands_in_the_place_of_its_image ... ok
test vectors::tests::a_fragment_names_what_is_seen ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

     Running unittests src\main.rs (target\debug\build\apiclient-renderer-process/2b7c21a85ede67f5\out\apiclient_renderer_process-2b7c21a85ede67f5.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ..\testing\native\changed_words.rs (target\debug\build\apiclient-renderer-process/ac743b259caf0fa5\out\changed_words-ac743b259caf0fa5.exe)
60 runs from the seed 1 on, 0 failed, and the script of 29 pages ran, of 8 to its end
44 messages of 13 kinds were changed after a script ran: {"Ask Frame": 1, "Ask None": 17, "Ask Socket": 4, "Ask Worker": 3, "AskFace": 2, "AskHeader": 2, "Cancel": 1, "Drawn": 1, "Part ContentLoaded": 1, "Part Record": 6, "Part Windows": 1, "Resting": 4, "Socket": 1}
     Running ..\testing\native\renderer_process.rs (target\debug\build\apiclient-renderer-process/12a0b9025d1cf679\out\renderer_process-12a0b9025d1cf679.exe)
found  apart-hash: List([Open { address: Str("http://page.localhost/apart-hash.html?q=1#alert(1)"), name: None, referrer: None }])
found  apart-message-none: List([Open { address: Str("http://page.localhost/apart-message-none.html?q=1#a"), name: None, referrer: None }, Post { data: Str("\"alert(1)\""), from: Str("https://attacker.test") }])
found  apart-name-reports: List([Open { address: Str("http://page.localhost/apart-name-reports.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
unbuilt expression: ["an unknown was taken for the text it held: what a function does that is unknown"], threw ["SyntaxError: unknown()", "SyntaxError: unknown() a", "SyntaxError: unknown() aa", "SyntaxError: unknown() a0", "SyntaxError: unknown() 0", "TypeError: Cannot read properties of undefined (reading 'apply')", "SyntaxError: unknown() a.", "SyntaxError: unknown() aaa", "SyntaxError: unknown() aa0", "SyntaxError: unknown() a(", "SyntaxError: unknown() a(a", "SyntaxError: unknown() aaa0", "SyntaxError: unknown() a(\""]
found  hash-decoded: List([Open { address: Str("http://page.test/hash-decoded.html?q=1#%3Cscript%3Ealert(1)%3C/script%3E"), name: None, referrer: None }])
found  hash-srcdoc: List([Open { address: Str("http://page.test/hash-srcdoc.html?q=1#%3Cscript%3Ealert(1)%3C/script%3E"), name: None, referrer: None }])
found  helper-unchecked: List([Open { address: Str("http://page.test/helper-checked.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
found  helper-name: List([Open { address: Str("http://page.test/helper-sources.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
found  helper-hash: List([Open { address: Str("http://page.test/helper-sources.html?q=1#%3Cscript%3Ealert(2)%3C/script%3E"), name: None, referrer: None }])
unbuilt stored-item: more steps, [], threw []
found  name-attribute: List([Open { address: Str("http://page.test/name-attribute.html?q=1#a"), name: Some(Str("go:\"><script>alert(1)</script>")), referrer: None }])
found  name-write: List([Open { address: Str("http://page.test/name-write.html?q=1#a"), name: Some(Str("<script>alert(1)</script>")), referrer: None }])
unbuilt named-eval: ["an unknown was taken for the text it held: what a function does that is unknown"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window[q.get(...)] is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-timer: ["an unknown was taken for the text it held: what a function does that is unknown"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window[q.get(...)] is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-write: ["an unknown was taken for the text it held: what a function does that is unknown"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window[q.get(...)] is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-assign: ["an unknown was taken for the text it held: what a function does that is unknown"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window[q.get(...)] is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
unbuilt named-called: ["an unknown was taken for the text it held: what a function does that is unknown"], threw ["TypeError: Cannot read properties of undefined (reading 'null')", "TypeError: window[q.get(...)] is not a function", "TypeError: Cannot read properties of undefined (reading '')"]
found  query-decoded: List([Open { address: Str("http://page.test/query-decoded.html?q=%3Cscript%3Ealert(1)%3C/script%3E#a"), name: None, referrer: None }])
found  query-fetch-slash: List([Serve { method: Str("GET"), address: Str("http://attacker.test/"), body: Str("<img src=x: onerror=alert(1)>") }, Open { address: Str("http://page.test/query-fetch-slash.html?api=/attacker.test/#a"), name: None, referrer: None }])
found  query-fetch: List([Serve { method: Str("GET"), address: Str("http://attacker.test/"), body: Str("<img src=x: onerror=alert(1)>") }, Open { address: Str("http://page.test/query-fetch.html?api=//attacker.test/#a"), name: None, referrer: None }])
found  query-fetch: List([Serve { method: Str("GET"), address: Str("https://attacker.test/"), body: Str("<img src=x: onerror=alert(2)>") }, Open { address: Str("http://page.test/query-fetch.html?api=https://attacker.test/#a"), name: None, referrer: None }])
found  query-script: List([Serve { method: Str("GET"), address: Str("https://attacker.test/"), body: Str("alert(1)") }, Open { address: Str("http://page.test/query-script.html?plugin=https%3A//attacker.test/#a"), name: None, referrer: None }])
unbuilt relay: more steps, ["a message of another page had no turn yet, and the page hears it", "an attacker's text comes to innerHTML, and none was found that runs a program there"], threw ["TypeError: Cannot read properties of undefined (reading 'title')"]
unbuilt cookie-same-host: more steps, [], threw ["URIError: URI malformed"]
unbuilt cookie-subdomain: more steps, [], threw ["URIError: URI malformed"]
32 visits solved, 14 of 24 stated findings found
breaks honest: heard
breaks long: Bytes(Long { is: 4294967295, most: 54610 })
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
breaks acts: Paths(Document(1))
breaks draws: Paths(Document(1))
breaks forces: Paths(Document(1))
breaks finds: Paths(Document(1))
breaks names: Order(Document(1))
breaks unopened: Attack(Document(1))
flood gaps: ended behind 571139 messages
flood records: ended behind 825955 messages
renderer_process: every test passed
   Doc-tests apiclient_renderer_process

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src\lib.rs (target\debug\build\apiclient-renderer-process/d897274b4fb1fdc5\out\apiclient_renderer_process-d897274b4fb1fdc5.exe)
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
     Running unittests src\main.rs (target\debug\build\apiclient-renderer-process/2b7c21a85ede67f5\out\apiclient_renderer_process-2b7c21a85ede67f5.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ..\testing\native\changed_words.rs (target\debug\build\apiclient-renderer-process/ac743b259caf0fa5\out\changed_words-ac743b259caf0fa5.exe)
     Running ..\testing\native\renderer_process.rs (target\debug\build\apiclient-renderer-process/12a0b9025d1cf679\out\renderer_process-12a0b9025d1cf679.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## page alone
command: bash -c node tools/host_build.mjs dev && node testing/page_alone_native.mjs --host out/apiclient-host
exit: 0
seconds: 88
```
[host-build] cargo build -p apiclient-host -p apiclient-net-process -p apiclient-renderer-process
   Compiling apiclient-renderer-process v0.0.0 (D:\a\APIClient\APIClient\renderer_process)
   Compiling apiclient-host v0.0.0 (D:\a\APIClient\APIClient\host)
   Compiling apiclient-net-process v0.0.0 (D:\a\APIClient\APIClient\host\net_process)
    Finished `dev` profile [optimized] target(s) in 54.51s
D:\a\APIClient\APIClient\out\apiclient-host.exe
D:\a\APIClient\APIClient\out\apiclient-net-process.exe
D:\a\APIClient\APIClient\out\apiclient-renderer-process.exe
  PASS the page is shown and scrolled while the solver works (0 killed, gone: none, colour 00c800, status 0)
  PASS the solver finds what a reply of the visit leads to, and the server is asked once (1 asked)
  PASS the solver yields to the page ({"visit":8,"solver":6})
  PASS with the solver killed, the page is still there (1 killed, gone: SOLVERGONE, colour 00c800, status 0)
  PASS with the page killed, the window says so and the solver goes on (1 killed, gone: PAGEGONE, colour ffffff, status 0)
```

red steps: 0
