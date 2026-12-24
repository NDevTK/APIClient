# host matrix
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 999f8bb1259aa005f8a48d170eafbdd6b69de177
run: https://github.com/NDevTK/APIClient/actions/runs/51512696615 attempt 1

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
seconds: 23
```
    Updating crates.io index
 Downloading crates ...
  Downloaded sha2 v0.10.9
  Downloaded windows-link v0.2.1
  Downloaded block-buffer v0.10.4
  Downloaded crypto-common v0.1.7
  Downloaded version_check v0.9.5
  Downloaded cpufeatures v0.2.17
  Downloaded typenum v1.20.1
  Downloaded digest v0.10.7
  Downloaded generic-array v0.14.7
  Downloaded cfg-if v1.0.5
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
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 20.59s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 22
```
   Compiling typenum v1.20.1
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling windows-link v0.2.1
   Compiling cpufeatures v0.2.17
   Compiling cfg-if v1.0.5
   Compiling windows-sys v0.61.2
   Compiling generic-array v0.14.7
   Compiling crypto-common v0.1.7
   Compiling block-buffer v0.10.4
   Compiling digest v0.10.7
   Compiling sha2 v0.10.9
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 12.62s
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
alternate desktop	("sbox_alternate_desktop_0x1AD0|sbox_alternate_desktop_0x1AD0", Code(0))	"Default"	holds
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
seconds: 5
```
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3.64s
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

## engine processes against the zone
command: cargo test --locked --profile host-dev -p apiclient-engine --test engine_process_ends
exit: 0
seconds: 667
```
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling hashbrown v0.16.1
   Compiling bumpalo v3.20.4
   Compiling gimli v0.33.0
   Compiling cranelift-bforest v0.138.0
   Compiling digest v0.10.7
   Compiling postcard v1.2.0
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling rustc-hash v2.1.3
   Compiling arbitrary v1.5.0
   Compiling cpufeatures v0.2.17
   Compiling cranelift-control v0.138.0
   Compiling sha2 v0.10.9
   Compiling regalloc2 v0.15.3
   Compiling winapi-util v0.1.11
   Compiling semver v1.0.28
   Compiling bitflags v2.13.2
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling shlex v2.0.1
   Compiling find-msvc-tools v0.1.16
   Compiling libc v0.2.191
   Compiling cc v1.12.0
   Compiling wasmparser v0.263.0
   Compiling termcolor v1.4.1
   Compiling memchr v2.8.3
   Compiling leb128fmt v0.1.0
   Compiling wasm-encoder v0.263.0
   Compiling object v0.40.0
   Compiling wasmprinter v0.263.0
   Compiling wasmtime v51.0.0
   Compiling apiclient-fonts v0.0.0 (D:\a\APIClient\APIClient\host\fonts)
   Compiling either v1.19.0
   Compiling wasmtime-internal-component-util v51.0.0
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
   Compiling apiclient-images v0.0.0 (D:\a\APIClient\APIClient\host\images)
   Compiling apiclient-sandbox v0.0.0 (D:\a\APIClient\APIClient\host\sandbox)
   Compiling apiclient-check v0.0.0 (D:\a\APIClient\APIClient\host\check)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 10m 47s
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-c0fd99d572ef4f54.exe)
@PROCESS {"role":"engine","zone_pid":7380,"pids":[1788]}
stand-in output
@ENDED {"role":"engine","zone_pid":7380,"pids":[1788],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[8744]}
@ENDED {"role":"engine","zone_pid":7380,"pids":[8744],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[5140]}
@ENDED {"role":"engine","zone_pid":7380,"pids":[5140],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[2040]}
@ENDED {"role":"engine","zone_pid":7380,"pids":[2040],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[5988]}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[8920]}
stand-in output
@ENDED {"role":"engine","zone_pid":7380,"pids":[8920],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[3712]}
stand-in output
@ENDED {"role":"engine","zone_pid":7380,"pids":[3712],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[8900]}
stand-in output
@PROCESS {"role":"engine","zone_pid":7380,"pids":[2716]}
stand-in output
@ENDED {"role":"engine","zone_pid":7380,"pids":[2716],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[5592]}
@ENDED {"role":"engine","zone_pid":7380,"pids":[5592],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[5360]}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[8176]}
@ENDED {"role":"engine","zone_pid":7380,"pids":[8176],"exit":"code","status":0}
@ENDED {"role":"engine","zone_pid":7380,"pids":[5360],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[5112]}
@ENDED {"role":"engine","zone_pid":7380,"pids":[5112],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":7380,"pids":[8196]}
@ENDED {"role":"engine","zone_pid":7380,"pids":[8196],"exit":"terminated","status":-1073740791}
engine_process_ends: every row holds
```
ran:
```
     Running ..\..\testing\native\engine_process_ends.rs (target\host-dev\deps\engine_process_ends-c0fd99d572ef4f54.exe)
engine_process_ends: every row holds
```

red steps: 0
