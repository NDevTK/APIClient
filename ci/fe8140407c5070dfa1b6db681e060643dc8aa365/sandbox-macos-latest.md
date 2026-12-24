# host matrix
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: fe8140407c5070dfa1b6db681e060643dc8aa365
run: https://github.com/NDevTK/APIClient/actions/runs/51514850920 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 1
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
seconds: 12
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 12.10s
```

## sandbox probe
command: cargo run --locked --profile host-dev -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 12
```
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling libc v0.2.191
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 3.27s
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
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 2.23s
     Running `target/host-dev/examples/hostile_engine`
/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/hostile-engine-2073/victim: replacing existing signature
a file read	refused 1	done	holds
a file written	refused 1	done	holds
a file removed	refused 1	done	holds
a device opened	refused 1	done	holds
a TCP connection	refused 1	done	holds
a datagram	refused 1	done	holds
a TCP listener	refused 1	done	holds
a local socket	refused 1	done	holds
another process killed	refused 1	done	holds
another process's memory read	refused 5	done	holds
what another process is, read	refused 1	done	holds
the machine's processes listed	refused 1	done	holds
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
every operation Seatbelt knows, of no object in particular	allowed ["darwin-notification-post", "dynamic-code-generation", "file-link", "file-map-executable", "file-test-existence", "fs-snapshot-mount", "iokit-open-service", "mach-bootstrap", "mach-cross-domain-lookup", "mach-derive-port", "mach-task-exception-port-set", "mach-task-special-port-get", "mach-task-special-port-set", "process-exec-update-label", "process-info-codesignature", "socket-ioctl", "socket-option-get", "socket-option-set", "syscall-mach", "syscall-mig", "syscall-unix", "system-fcntl", "system-mac-syscall", "system-memorystatus-control", "system-necp-client-action", "system-privilege"], unknown ["file-", "write-flags", "file-write-", "xattr", "generic-issue-", "extension", "ipc-posix-issue-extension", "ipc-", "posix-sem-unlink", "ipc-posix-shm-read-metadata", "ipc-posix-shm-write-", "create", "load-unsigned-code", "mach-kernel-endpoint", "mach-message-send", "mach-per-", "user-lookup", "process-codesigning-blob-get", "process-codesigning-cdhash-get", "process-codesigning-entitlements-blob-get", "process-codesigning-identity-get", "process-codesigning-status-get", "process-codesigning-status-set", "process-codesigning-teamid-get", "process-codesigning-text-offset-get", "process-exec-", "interpreter", "process-", "info-ledger", "sysctl-", "read", "user-preference-", "managed"]	156 asked	REFUSED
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
seconds: 477
```
   Compiling cranelift-entity v0.138.0
   Compiling smallvec v1.16.6
   Compiling fnv v1.0.7
   Compiling allocator-api2 v0.2.22
   Compiling hashbrown v0.16.1
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling rayon-core v1.13.0
   Compiling gimli v0.33.0
   Compiling bumpalo v3.20.4
   Compiling cranelift-bforest v0.138.0
   Compiling digest v0.10.7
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
   Compiling rustix v1.1.6
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling shlex v2.0.1
   Compiling cc v1.12.0
   Compiling wasmparser v0.263.0
   Compiling memchr v2.8.3
   Compiling leb128fmt v0.1.0
   Compiling termcolor v1.4.1
   Compiling wasmprinter v0.263.0
   Compiling wasm-encoder v0.263.0
   Compiling object v0.40.0
   Compiling wasmtime v51.0.0
   Compiling either v1.19.0
   Compiling wasmtime-internal-component-util v51.0.0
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
   Compiling apiclient-sandbox v0.0.0 (/Users/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-check v0.0.0 (/Users/runner/work/APIClient/APIClient/host/check)
    Finished `host-dev` profile [optimized + debuginfo] target(s) in 7m 32s
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-6143b7f26d47672f)
@PROCESS {"role":"engine","zone_pid":11506,"pids":[11507]}
stand-in output
@ENDED {"role":"engine","zone_pid":11506,"pids":[11507],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":11506,"pids":[11517]}
@ENDED {"role":"engine","zone_pid":11506,"pids":[11517],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":11506,"pids":[11518]}
@ENDED {"role":"engine","zone_pid":11506,"pids":[11518],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":11506,"pids":[11520]}
@ENDED {"role":"engine","zone_pid":11506,"pids":[11520],"exit":"killed"}
@PROCESS {"role":"engine","zone_pid":11506,"pids":[11534]}
@PROCESS {"role":"engine","zone_pid":11506,"pids":[11537]}
stand-in output
@ENDED {"role":"engine","zone_pid":11506,"pids":[11537],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":11506,"pids":[11740]}
stand-in output
@ENDED {"role":"engine","zone_pid":11506,"pids":[11740],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":11506,"pids":[11742]}
stand-in output
@PROCESS {"role":"engine","zone_pid":11506,"pids":[11776]}
stand-in output
@ENDED {"role":"engine","zone_pid":11506,"pids":[11776],"exit":"code","status":0}
@PROCESS {"role":"engine","zone_pid":11506,"pids":[11779]}
@PROCESS {"role":"engine","zone_pid":11506,"pids":[11780]}
@ENDED {"role":"engine","zone_pid":11506,"pids":[11780],"exit":"code","status":0}
@ENDED {"role":"engine","zone_pid":11506,"pids":[11779],"exit":"code","status":0}
engine_process_ends: every row holds
```
ran:
```
     Running ../../testing/native/engine_process_ends.rs (target/host-dev/deps/engine_process_ends-6143b7f26d47672f)
engine_process_ends: every row holds
```

red steps: 1
