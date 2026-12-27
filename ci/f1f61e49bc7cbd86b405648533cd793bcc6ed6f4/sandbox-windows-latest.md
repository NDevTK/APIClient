# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: f1f61e49bc7cbd86b405648533cd793bcc6ed6f4
run: https://github.com/NDevTK/APIClient/actions/runs/52029019212 attempt 1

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
    Finished `dev` profile [optimized] target(s) in 10.04s
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 23
```
   Compiling windows-link v0.2.1
   Compiling crypto v0.0.0 (D:\a\APIClient\APIClient\crypto)
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling windows-sys v0.61.2
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `dev` profile [optimized] target(s) in 14.81s
     Running `target\debug\examples\sandbox_probe.exe`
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
alternate desktop	("sbox_alternate_desktop_0x578|sbox_alternate_desktop_0x578", Code(0))	"Default"	holds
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

