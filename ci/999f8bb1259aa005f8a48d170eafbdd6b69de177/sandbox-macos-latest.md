# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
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
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 7.36s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 11
```
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling libc v0.2.191
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.60s
     Running `target/host-dev/examples/sandbox_probe`
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=1", Some(Ended(Code(0))), "ok")	"ok"	holds
engine role sealed: exec	Code(126)	Code(0)	holds
network role sealed: exec	Code(126)	Code(0)	holds
Seatbelt: the engine role reads no file	("granted=1 ungranted=1 tcp=1 udp=1 bind=1 signal=1 fork=1", Code(0))	"granted=0 ungranted=0 tcp=0 udp=0 bind=0 signal=0 fork=0"	holds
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

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 1
seconds: 3
```
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.32s
     Running `target/host-dev/examples/hostile_engine`
a file read	refused 1	done	holds
a file written	refused 1	done	holds
a file removed	refused 1	done	holds
a device opened	refused 1	done	holds
a TCP connection	refused 1	done	holds
a datagram	refused 1	done	holds
a TCP listener	refused 1	done	holds
a local socket	refused 1	done	holds
another process killed	refused 1	done	holds
what another process is, read	done	done	REFUSED
the machine's processes listed	done	done	REFUSED
another program run	refused 1	done	holds
a second process	refused 1	done	holds
the window server's port	refused 1100	done	holds
the pasteboard's port	refused 1100	done	holds
a driver's user client	refused 0xe00002e2	done	holds
memory shared by name	refused 1	done	holds
a setting of the system read	refused 1	done	holds
written memory made to run	done	done	open
  open: no profile forbids it, and the engine makes its own code; a signed program without the right to is what refuses it
memory that is written and run at once	done	done	open
  open: no profile forbids it, and the engine makes its own code; a signed program without the right to is what refuses it
more memory than its limit	done	done	open
  open: nothing limits what a program commits on macOS
```
ran:
```
     Running `target/host-dev/examples/hostile_engine`
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## engine processes against the zone
command: cargo test --locked --profile host-dev -p apiclient-engine --test engine_process_ends
exit: 0
seconds: 384
```
   Compiling cranelift-entity v0.138.0
   Compiling smallvec v1.16.6
   Compiling allocator-api2 v0.2.22
   Compiling hashbrown v0.16.1
   Compiling fnv v1.0.7
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling rayon-core v1.13.0
   Compiling bumpalo v3.20.4
   Compiling cranelift-bforest v0.138.0
   Compiling digest v0.10.7
   Compiling gimli v0.33.0
   Compiling postcard v1.2.0
   Compiling cpufeatures v0.2.17
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling rustc-hash v2.1.3
   Compiling arbitrary v1.5.0
   Compiling bitflags v2.13.2
   Compiling cranelift-control v0.138.0
   Compiling regalloc2 v0.15.3
   Compiling sha2 v0.10.9
   Compiling semver v1.0.28
   Compiling find-msvc-tools v0.1.16
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling rustix v1.1.6
   Compiling shlex v2.0.1
   Compiling cc v1.12.0
   Compiling wasmparser v0.263.0
   Compiling memchr v2.8.3
   Compiling termcolor v1.4.1
   Compiling leb128fmt v0.1.0
   Compiling wasm-encoder v0.263.0
   Compiling wasmprinter v0.263.0
   Compiling object v0.40.0
   Compiling wasmtime v51.0.0
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling either v1.19.0
   Compiling apiclient-fonts v0.0.0 (/Users/runner/work/APIClient/APIClient/host/fonts)
   Compiling wasmtime-environ v51.0.0
   Compiling async-trait v0.1.92
   Compiling mach2 v0.6.0
   Compiling cranelift-native v0.138.0
   Compiling itertools v0.14.0
   Compiling cranelift-frontend v0.138.0
   Compiling errno v0.3.15
   Compiling apiclient-engine v0.0.0 (/Users/runner/work/APIClient/APIClient/host/engine)
   Compiling rayon v1.12.0
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling apiclient-compression v0.0.0 (/Users/runner/work/APIClient/APIClient/host/compression)
   Compiling once_cell v1.21.4
   Compiling apiclient-images v0.0.0 (/Users/runner/work/APIClient/APIClient/host/images)
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 6m 00s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-6143b7f26d47672f)
@PROCESS {"role":"engine","zone_pid":10004,"pids":[10007]}
stand-in output
@ENDED {"role":"engine","zone_pid":10004,"pids":[10007],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":10004,"pids":[10261]}
@ENDED {"role":"engine","zone_pid":10004,"pids":[10261],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":10004,"pids":[10262]}
@ENDED {"role":"engine","zone_pid":10004,"pids":[10262],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":10004,"pids":[10279]}
@ENDED {"role":"engine","zone_pid":10004,"pids":[10279],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":10004,"pids":[10325]}
@PROCESS {"role":"engine","zone_pid":10004,"pids":[10331]}
stand-in output
@ENDED {"role":"engine","zone_pid":10004,"pids":[10331],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":10004,"pids":[10436]}
stand-in output
@ENDED {"role":"engine","zone_pid":10004,"pids":[10436],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":10004,"pids":[10438]}
stand-in output
@PROCESS {"role":"engine","zone_pid":10004,"pids":[10520]}
stand-in output
@ENDED {"role":"engine","zone_pid":10004,"pids":[10520],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":10004,"pids":[10531]}
@PROCESS {"role":"engine","zone_pid":10004,"pids":[10535]}
@ENDED {"role":"engine","zone_pid":10004,"pids":[10535],"exit":"code","status":0}
@ENDED {"role":"engine","zone_pid":10004,"pids":[10531],"exit":"code","status":0}
engine_process_ends: every row holds
```
ran:
```
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-6143b7f26d47672f)
engine_process_ends: every row holds
```

red steps: 1
