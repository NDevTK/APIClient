# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 1421a616ec1d57e0b61be4c668d7347cd13c3447
run: https://github.com/NDevTK/APIClient/actions/runs/51507217848 attempt 1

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
  Downloaded cfg-if v1.0.5
  Downloaded block-buffer v0.10.4
  Downloaded sha2 v0.10.9
  Downloaded generic-array v0.14.7
  Downloaded cpufeatures v0.2.17
  Downloaded digest v0.10.7
  Downloaded version_check v0.9.5
  Downloaded typenum v1.20.1
  Downloaded windows-link v0.2.1
  Downloaded crypto-common v0.1.7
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
    Checking block-buffer v0.10.4
    Checking crypto-common v0.1.7
    Checking digest v0.10.7
    Checking sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 14.47s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 1
seconds: 21
```
   Compiling typenum v1.20.1
   Compiling windows-link v0.2.1
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling cpufeatures v0.2.17
   Compiling cfg-if v1.0.5
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 12.63s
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
alternate desktop	("sbox_alternate_desktop_0xD0|sbox_alternate_desktop_0xD0", Code(0))	"Default"	holds
untrusted integrity: a write to an object labelled low	("5", "0")	"0"	holds
lockdown default DACL: a new object grants the logon session nothing	"0"	0	REFUSED
handle closer: handles the program started with	"[0, 0, 0]"	("[1, 1, 1]", "KsecDD=0 DeviceApi=87 [0, 1, 1] DeviceApi\\CMApi=0 [1, 1, 1] counters=0x0")	holds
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
error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```
ran:
```
     Running `target\host-dev\examples\sandbox_probe.exe`
```
reasons:
```
42-AppContainer: a file granted to the network role's package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
43-low-privilege AppContainer: a file granted to every app package	("ac=1 granted=0 ungranted=5 packages_before=0 packages_after=5", Code(0))	"ac=0 granted=0 ungranted=0 packages=0"	holds
44-pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
45:error: process didn't exit successfully: `target\host-dev\examples\sandbox_probe.exe` (exit code: 1)
```

red steps: 1
