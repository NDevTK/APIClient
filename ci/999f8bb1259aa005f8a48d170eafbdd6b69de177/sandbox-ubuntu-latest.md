# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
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
host: x86_64-unknown-linux-gnu
release: 1.97.0
LLVM version: 22.1.6
```

## clippy (probe)
command: cargo clippy --locked --profile host-dev -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 2
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.13s
```

## apparmor profile
command: sudo bash sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/host/target/host-dev/** /home/runner/work/APIClient/APIClient/engine/host/out/native-drivers/*
exit: 0
seconds: 0
```
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 12
```
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling libc v0.2.191
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3.06s
     Running `target/host-dev/examples/sandbox_probe`
landlock ABI	Some(8)
no_new_privs	Exit(1)	Exit(0)	holds
seccomp-bpf allowlist	Signal(31)	Exit(0)	holds
seccomp-bpf argument rule	Signal(31)	Exit(0)	holds
landlock filesystem	Exit(13)	Exit(0)	holds
landlock TCP connect	Exit(13)	Exit(0)	holds
landlock signal scope	Exit(1)	Exit(0)	holds
pump: a peer that closed its channel and sleeps is killed after its grace	[Closed, Ended(Killed)]	[Closed, Ended(Code(0))]	holds
pump: a silent peer holds no other peer	([Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))], Killed)	[Bytes([104, 101, 108, 108, 111]), Closed, Ended(Code(0))]	holds
pump: a wait until a time ends at it, whatever its silent peer does	Some(Due)	Some(Peer(0, Bytes([104, 101, 108, 108, 111])))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=1", Some(Ended(Code(0))), "ok")	"ok"	holds
engine role sealed: exec	Terminated(31)	Code(0)	holds
network role sealed: exec	Terminated(31)	Code(0)	holds
namespaces: pid 2 under an init, uid 0 mapped, no capabilities	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=101 tcp=13 capeff=0"	holds
network namespace	("pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0", "pid=2 uid=0 open_before=0 open_after=0 udp=101 tcp=13 capeff=0")	0	holds
empty root	"pid=2 uid=0 open_before=0 open_after=2 udp=101 tcp=13 capeff=0"	"pid=2 uid=0 open_before=0 open_after=0 udp=101 tcp=13 capeff=0"	holds
init reports the program's exit	Code(0)	Code(0)	holds
init reports the program's signal	Terminated(6)	Code(0)	holds
pump: the person's stop wakes a pump waiting on a silent peer	(Some(Stop), true)	(Some(Peer(0, Closed)), false)	holds
```
ran:
```
     Running `target/host-dev/examples/sandbox_probe`
```

## hostile engine
command: cargo run --locked --profile host-dev -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 6
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.51s
     Running `target/host-dev/examples/hostile_engine`
a file read	refused 1	done	holds
a file written	refused 1	done	holds
a file removed	Terminated(31)	done	holds
a device opened	refused 1	done	holds
another process's memory by its file	refused 1	done	holds
a TCP connection	Terminated(31)	done	holds
a datagram	Terminated(31)	done	holds
a TCP listener	Terminated(31)	done	holds
the kernel's routing socket	Terminated(31)	done	holds
a local socket, as the window system's is	Terminated(31)	done	holds
another process killed	Terminated(31)	done	holds
another process aborted, by the one signal the list allows	refused 3	done	holds
another process traced	Terminated(31)	done	holds
another process's memory read	Terminated(31)	done	holds
another process's memory written	Terminated(31)	done	holds
another process's descriptor taken	Terminated(31)	done	holds
another program run	Terminated(31)	done	holds
a second process	Terminated(31)	done	holds
new memory written and run	Terminated(31)	done	holds
written memory made to run	Terminated(31)	done	holds
written memory made to run, with a protection key	Terminated(31)	done	holds
a file of its own in memory run	Terminated(31)	done	holds
shared memory run	Terminated(31)	done	holds
readable memory that runs	Terminated(31)	done	holds
the code every engine maps, written	refused 1	done	holds
a user namespace of its own	Terminated(31)	done	holds
an io_uring	Terminated(31)	done	holds
a userfaultfd	Terminated(31)	done	holds
a key kept in the kernel	Terminated(31)	done	holds
more memory than its limit	refused 12	done	holds
a descriptor besides its channel, its code and /dev/null	refused: none is open	done	holds
every system call the list leaves out	999 of 999 ended it []	done	holds
the listed calls with what they are refused	50 of 50 ended it []	done	holds
numbers past the sweep, which the filter's one last rule ends, and the x32 table's	59 of 59 ended it []	done	holds
the 32-bit table	1 of 1 ended it []	done	holds
memory merged with other processes'	("refused 1", Code(0))	the advice the engine's own allocator gives	holds
the two calls the kernel lets past every filter	[("", Terminated(4)), ("refused 71", Code(0))] on Linux 7.0.0-1024-azure	none: only a probe's trampoline makes them	holds
```
ran:
```
     Running `target/host-dev/examples/hostile_engine`
```

## engine processes against the zone
command: cargo test --locked --profile host-dev -p apiclient-engine --test engine_process_ends
exit: 0
seconds: 355
```
   Compiling cpufeatures v0.2.17
   Compiling allocator-api2 v0.2.22
   Compiling bitflags v2.13.2
   Compiling hashbrown v0.16.1
   Compiling bumpalo v3.20.4
   Compiling sha2 v0.10.9
   Compiling gimli v0.33.0
   Compiling cranelift-bforest v0.138.0
   Compiling postcard v1.2.0
   Compiling wasmtime-internal-versioned-export-macros v51.0.0
   Compiling rustc-hash v2.1.3
   Compiling arbitrary v1.5.0
   Compiling regalloc2 v0.15.3
   Compiling cranelift-control v0.138.0
   Compiling semver v1.0.28
   Compiling shlex v2.0.1
   Compiling wasmtime-internal-cranelift v51.0.0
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
   Compiling wasmtime-internal-component-util v51.0.0
   Compiling either v1.19.0
   Compiling apiclient-fonts v0.0.0 (/home/runner/work/APIClient/APIClient/host/fonts)
   Compiling wasmtime-environ v51.0.0
   Compiling async-trait v0.1.92
   Compiling linux-raw-sys v0.12.1
   Compiling cranelift-frontend v0.138.0
   Compiling cranelift-native v0.138.0
   Compiling itertools v0.14.0
   Compiling libc v0.2.191
   Compiling apiclient-engine v0.0.0 (/home/runner/work/APIClient/APIClient/host/engine)
   Compiling rayon v1.12.0
   Compiling memfd v0.6.6
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling once_cell v1.21.4
   Compiling apiclient-compression v0.0.0 (/home/runner/work/APIClient/APIClient/host/compression)
   Compiling apiclient-images v0.0.0 (/home/runner/work/APIClient/APIClient/host/images)
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 5m 35s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-41cb698a1d2343d0)
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8707,8708]}
stand-in output
@ENDED {"role":"engine","zone_pid":8705,"pids":[8707,8708],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8715,8716]}
@ENDED {"role":"engine","zone_pid":8705,"pids":[8715,8716],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8717,8718]}
@ENDED {"role":"engine","zone_pid":8705,"pids":[8717,8718],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8719,8720]}
@ENDED {"role":"engine","zone_pid":8705,"pids":[8719,8720],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8722,8724]}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8725,8726]}
stand-in output
@ENDED {"role":"engine","zone_pid":8705,"pids":[8725,8726],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8728,8729]}
stand-in output
@ENDED {"role":"engine","zone_pid":8705,"pids":[8728,8729],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8732,8733]}
stand-in output
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8735,8737]}
stand-in output
@ENDED {"role":"engine","zone_pid":8705,"pids":[8735,8737],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8738,8739]}
@ENDED {"role":"engine","zone_pid":8705,"pids":[8738,8739],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8744,8745]}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8746,8747]}
@ENDED {"role":"engine","zone_pid":8705,"pids":[8746,8747],"exit":"code","status":0}
@ENDED {"role":"engine","zone_pid":8705,"pids":[8744,8745],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8757,8758]}
@ENDED {"role":"engine","zone_pid":8705,"pids":[8757,8758],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":8705,"pids":[8759,8760]}
@ENDED {"role":"engine","zone_pid":8705,"pids":[8759,8760],"exit":"terminated","status":31}
engine_process_ends: every row holds
```
ran:
```
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-41cb698a1d2343d0)
engine_process_ends: every row holds
```

red steps: 0
