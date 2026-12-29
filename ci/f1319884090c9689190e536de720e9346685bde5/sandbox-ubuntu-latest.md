# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: f1319884090c9689190e536de720e9346685bde5
run: https://github.com/NDevTK/APIClient/actions/runs/52445513663 attempt 1

## toolchain
command: rustc -vV
exit: 0
seconds: 0
```
rustc 1.101.0 (4fe83d837 2026-12-22)
binary: rustc
commit-hash: 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25
commit-date: 2026-12-22
host: x86_64-unknown-linux-gnu
release: 1.101.0
LLVM version: 23.1.8
```

## clippy (probe)
command: cargo clippy --locked -p apiclient-sandbox --features probe --all-targets -- -D warnings
exit: 0
seconds: 2
```
    Updating crates.io index
 Downloading crates ...
  Downloaded libc v0.2.191
   Compiling libc v0.2.191
    Checking apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
    Checking apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 1.45s
```

## apparmor profile
command: sudo bash host/sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/target/debug/** /home/runner/work/APIClient/APIClient/out/**
exit: 0
seconds: 0
```
```

## windows
command: xvfb-run -a -s -screen 0 1280x800x24 cargo test --locked -p apiclient-window --test system
exit: 0
seconds: 36
```
   Compiling cfg-if v1.0.5
   Compiling pkg-config v0.3.34
   Compiling bitflags v2.13.2
   Compiling proc-macro2 v1.0.107
   Compiling rustix v1.1.6
   Compiling libloading v0.8.9
   Compiling unicode-ident v1.0.27
   Compiling linux-raw-sys v0.12.1
   Compiling once_cell v1.21.4
   Compiling quote v1.0.47
   Compiling shlex v2.0.1
   Compiling find-msvc-tools v0.1.16
   Compiling log v0.4.35
   Compiling cc v1.12.0
   Compiling wayland-sys v0.31.11
   Compiling dlib v0.5.3
   Compiling scoped-tls v1.0.1
   Compiling smallvec v1.16.6
   Compiling downcast-rs v1.2.1
   Compiling memchr v2.8.3
   Compiling wayland-client v0.31.15
   Compiling quick-xml v0.41.0
   Compiling libc v0.2.191
   Compiling wayland-backend v0.3.17
   Compiling syn v2.0.119
   Compiling wayland-scanner v0.31.11
   Compiling rustix v0.38.44
   Compiling thiserror v1.0.69
   Compiling linux-raw-sys v0.4.15
   Compiling slab v0.4.12
   Compiling tracing-core v0.1.36
   Compiling thiserror-impl v1.0.69
   Compiling zerocopy v0.8.66
   Compiling pin-project-lite v0.2.18
   Compiling version_check v0.9.5
   Compiling getrandom v0.4.3
   Compiling as-raw-xcb-connection v1.0.1
   Compiling ahash v0.8.15
   Compiling tracing v0.1.44
   Compiling memmap2 v0.9.12
   Compiling x11-dl v2.21.0
   Compiling tiny-xlib v0.2.5
   Compiling polling v3.11.0
   Compiling gethostname v1.1.0
   Compiling xkeysym v0.2.1
   Compiling calloop v0.13.0
   Compiling wayland-protocols v0.32.13
   Compiling smithay-client-toolkit v0.19.2
   Compiling cfg_aliases v0.2.2
   Compiling cursor-icon v1.2.0
   Compiling xcursor v0.3.11
   Compiling x11rb-protocol v0.13.2
   Compiling wayland-cursor v0.31.14
   Compiling wayland-csd-frame v0.3.0
   Compiling winit v0.30.12
   Compiling calloop-wayland-source v0.3.0
   Compiling bytemuck v1.25.2
   Compiling raw-window-handle v0.6.2
   Compiling ctor v0.10.1
   Compiling wayland-protocols-wlr v0.3.12
   Compiling x11rb v0.13.2
   Compiling wayland-protocols-plasma v0.3.12
   Compiling xkbcommon-dl v0.4.2
   Compiling dpi v0.1.2
   Compiling fastrand v2.5.0
   Compiling percent-encoding v2.3.2
   Compiling smol_str v0.2.2
   Compiling softbuffer v0.4.8
   Compiling apiclient-window v0.0.0 (/home/runner/work/APIClient/APIClient/host/window)
    Finished `test` profile [optimized] target(s) in 33.93s
     Running tests/system.rs (target/debug/build/apiclient-window/eee9cdf1835f0cc5/out/system-eee9cdf1835f0cc5)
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
     Running tests/system.rs (target/debug/build/apiclient-window/eee9cdf1835f0cc5/out/system-eee9cdf1835f0cc5)
```

## sandbox probe
command: cargo run --locked -p apiclient-sandbox --features probe --example sandbox_probe
exit: 0
seconds: 13
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
   Compiling apiclient-check v0.0.0 (/home/runner/work/APIClient/APIClient/host/check)
    Finished `dev` profile [optimized] target(s) in 1.45s
     Running `target/debug/examples/sandbox_probe`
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
pump: who is always due hears its peers	Some(Some(Peer(0, Bytes([104, 101, 108, 108, 111]))))	Some(Some(Due))	holds
network role sealed: own socket and name lookup	Code(10)	13	holds
network role sealed: the terminal that the host writes to is not read	Some(10)	Some(11)	holds
network role sealed: a handed socket sends and receives, its own connect is refused	("handed=ok own=1", Some(Ended(Code(0))), "ok")	"ok"	holds
renderer role sealed: exec	Terminated(31)	Code(0)	holds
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
     Running `target/debug/examples/sandbox_probe`
```

