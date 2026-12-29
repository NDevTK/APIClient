# host matrix
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: fbf7a6d84989a8d79ae6452883c9a762b3e213de
run: https://github.com/NDevTK/APIClient/actions/runs/52445761344 attempt 1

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
    Finished `dev` profile [optimized] target(s) in 1.78s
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
seconds: 47
```
   Compiling cfg-if v1.0.5
   Compiling pkg-config v0.3.34
   Compiling bitflags v2.13.2
   Compiling rustix v1.1.6
   Compiling proc-macro2 v1.0.107
   Compiling libloading v0.8.9
   Compiling unicode-ident v1.0.27
   Compiling linux-raw-sys v0.12.1
   Compiling once_cell v1.21.4
   Compiling quote v1.0.47
   Compiling log v0.4.35
   Compiling find-msvc-tools v0.1.16
   Compiling shlex v2.0.1
   Compiling wayland-sys v0.31.11
   Compiling cc v1.12.0
   Compiling dlib v0.5.3
   Compiling scoped-tls v1.0.1
   Compiling downcast-rs v1.2.1
   Compiling smallvec v1.16.6
   Compiling memchr v2.8.3
   Compiling wayland-client v0.31.15
   Compiling libc v0.2.191
   Compiling quick-xml v0.41.0
   Compiling wayland-backend v0.3.17
   Compiling syn v2.0.119
   Compiling rustix v0.38.44
   Compiling wayland-scanner v0.31.11
   Compiling thiserror v1.0.69
   Compiling linux-raw-sys v0.4.15
   Compiling version_check v0.9.5
   Compiling slab v0.4.12
   Compiling as-raw-xcb-connection v1.0.1
   Compiling tracing-core v0.1.36
   Compiling thiserror-impl v1.0.69
   Compiling zerocopy v0.8.66
   Compiling getrandom v0.4.3
   Compiling pin-project-lite v0.2.18
   Compiling tracing v0.1.44
   Compiling ahash v0.8.15
   Compiling memmap2 v0.9.12
   Compiling polling v3.11.0
   Compiling gethostname v1.1.0
   Compiling tiny-xlib v0.2.5
   Compiling x11-dl v2.21.0
   Compiling smithay-client-toolkit v0.19.2
   Compiling cfg_aliases v0.2.2
   Compiling wayland-protocols v0.32.13
   Compiling calloop v0.13.0
   Compiling cursor-icon v1.2.0
   Compiling xcursor v0.3.11
   Compiling x11rb-protocol v0.13.2
   Compiling xkeysym v0.2.1
   Compiling calloop-wayland-source v0.3.0
   Compiling wayland-cursor v0.31.14
   Compiling wayland-csd-frame v0.3.0
   Compiling winit v0.30.12
   Compiling bytemuck v1.25.2
   Compiling raw-window-handle v0.6.2
   Compiling ctor v0.10.1
   Compiling wayland-protocols-wlr v0.3.12
   Compiling wayland-protocols-plasma v0.3.12
   Compiling x11rb v0.13.2
   Compiling xkbcommon-dl v0.4.2
   Compiling dpi v0.1.2
   Compiling percent-encoding v2.3.2
   Compiling fastrand v2.5.0
   Compiling smol_str v0.2.2
   Compiling softbuffer v0.4.8
   Compiling apiclient-window v0.0.0 (/home/runner/work/APIClient/APIClient/host/window)
    Finished `test` profile [optimized] target(s) in 46.16s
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
    Finished `dev` profile [optimized] target(s) in 2.36s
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

## font process
command: cargo test --locked -p apiclient-fonts --no-fail-fast
exit: 0
seconds: 66
```
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9900,9901]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9900,9901],"exit":"code","status":0}
ok    too-long: /tmp/fonts-too-long-9872/fonts/b.ttf: the font process said what is no message: Long { is: 68157440, most: 61450 } (Code(0))
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9898,9899],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9902,9903]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9902,9903],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9904,9905]}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9906,9907]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9906,9907],"exit":"code","status":0}
ok    another-form: /tmp/fonts-another-form-9872/fonts/b.ttf: the font process answered with what is no record (Code(0))
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9904,9905],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9908,9909]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9908],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9910,9911]}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9912,9913]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9912,9913],"exit":"code","status":0}
ok    a-part: /tmp/fonts-a-part-9872/fonts/b.ttf: the font process ended (Code(0))
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9910,9911],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9914,9915]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9914,9915],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9916,9917]}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9918,9919]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9918,9919],"exit":"code","status":0}
ok    another-file: /tmp/fonts-another-file-9872/fonts/b.ttf: the font process spoke of what it was not given (Code(0))
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9916,9917],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9920,9921]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9920,9921],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9922,9923]}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9924,9925]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9924,9925],"exit":"code","status":0}
ok    without-end: /tmp/fonts-without-end-9872/fonts/b.ttf: the font process left the zone waiting (Code(0))
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9922,9923],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9926,9927]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9926],"exit":"code","status":3}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9928,9929]}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9930,9931]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9930,9931],"exit":"code","status":0}
ok    ends: /tmp/fonts-ends-9872/fonts/b.ttf: the font process ended (Code(3))
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9928,9929],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9932,9933]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9932],"exit":"terminated","status":9}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9934,9935]}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9936,9937]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9936,9937],"exit":"code","status":0}
ok    killed: /tmp/fonts-killed-9872/fonts/b.ttf: the font process ended (Terminated(9))
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9934,9935],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9938,9939]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9938,9939],"exit":"killed"}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9942,9943]}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9944,9945]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9944,9945],"exit":"code","status":0}
ok    silent: /tmp/fonts-silent-9872/fonts/b.ttf: the font process left the zone waiting (Killed)
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9942,9943],"exit":"code","status":0}
@PROCESS {"role":"fonts","zone_pid":9872,"pids":[9946,9947]}
@ENDED {"role":"fonts","zone_pid":9872,"pids":[9946,9947],"exit":"code","status":0}
ok    the machine: Made { files: 53, read: 53, skipped: 0, fonts: 53, unread: [], refused: [] }
      Generic { kind: Standard, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(393692) bytes
      Generic { kind: Serif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(0), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(393692) bytes
      Generic { kind: SansSerif, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(1), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(410820) bytes
      Generic { kind: Monospace, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(2), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(343140) bytes
      Generic { kind: SystemUi, look: Look { weight: 400, width: 5, slant: Upright } }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 1046, language: Str("ru") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 1576, language: Str("ar") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 1488, language: Str("he") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 3585, language: Str("th") }: None, None bytes
      Character { character: 2325, language: Str("hi") }: None, None bytes
      Character { character: 19968, language: Str("ja") }: None, None bytes
      Character { character: 19968, language: Str("zh-CN") }: None, None bytes
      Character { character: 19968, language: Str("zh-TW") }: None, None bytes
      Character { character: 44032, language: Str("ko") }: None, None bytes
      Character { character: 8704, language: Str("en") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 128512, language: Str("en") }: Some(Font { file: File(3), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(759720) bytes
      Character { character: 128512, language: Str("und-Zsye") }: Some(Font { file: File(4), instance: 0, look: Look { weight: 400, width: 5, slant: Upright } }), Some(11020136) bytes
font_process: every row holds
   Doc-tests apiclient_fonts

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/build/apiclient-fonts/31100b8b01a299e6/out/apiclient_fonts-31100b8b01a299e6)
test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 30.68s
     Running ../../testing/native/font_process.rs (target/debug/build/apiclient-fonts/98484e9940c4a02c/out/font_process-98484e9940c4a02c)
font_process: every row holds
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## cookie process
command: cargo test --locked -p apiclient-cookies --no-fail-fast
exit: 0
seconds: 15
```
[host] @COOKIES the saved cookies were not read, as they are not sealed with the key that is there: /tmp/cookies-10066-file/Cookies (not opened 2)
ok    so is one that was changed: the saved cookies were not read, as they are not sealed with the key that is there: /tmp/cookies-10066-file/Cookies (not opened 2)
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10087,10088],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10089,10090]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10089],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10091,10092]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10091],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10093,10094]}
ok    ends: the others keep theirs, after 9.299821ms
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10093,10094],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10095,10096]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10095,10096],"exit":"terminated","status":9}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10097,10098]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10097],"exit":"terminated","status":9}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10099,10100]}
ok    killed: the others keep theirs, after 9.658396ms
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10099,10100],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10101,10102]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10101,10102],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10103,10104]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10103,10104],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10105,10106]}
ok    garbage: the others keep theirs, after 9.782535ms
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10105,10106],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10107,10108]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10107,10108],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10109,10110]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10109,10110],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10111,10112]}
ok    another-answer: the others keep theirs, after 10.067952ms
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10111,10112],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10113,10114]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10113,10114],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10116,10117]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10116,10117],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10118,10119]}
ok    line-end: the others keep theirs, after 9.548722ms
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10118,10119],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10120,10121]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10120,10121],"exit":"killed"}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10123,10124]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10123,10124],"exit":"killed"}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10125,10126]}
ok    silent: the others keep theirs, after 4.211547219s
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10125,10126],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10127,10128]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10127,10128],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10129,10130]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10129],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10131,10132]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10131],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10133,10134]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10133],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10135,10136]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10135],"exit":"code","status":3}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10137,10138]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10137,10138],"exit":"code","status":3}
[host] @COOKIES evil.test has no cookies until the browser is started again: the cookie process ended (Code(3)), 3 times over what it set
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10139,10140]}
ok    a hostile site: 7 processes, evil.test has no cookies until the browser is started again: the cookie process ended (Code(3)), 3 times over what it set
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10139,10140],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10141,10142]}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10141,10142],"exit":"code","status":0}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10143],"exit":"code","status":3}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10145],"exit":"code","status":3}
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10147],"exit":"code","status":3}
[host] @COOKIES the saved cookies were not read, as the cookie process ended (Code(3)): /tmp/cookies-10066-begins/Cookies (not opened 1)
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10149,10150]}
ok    a file that ends each process: ["the saved cookies were not read, as the cookie process ended (Code(3)): /tmp/cookies-10066-begins/Cookies (not opened 1)"]
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10149,10150],"exit":"code","status":0}
@PROCESS {"role":"cookies","zone_pid":10066,"pids":[10151,10152]}
      a question: half 110.446µs, 95 of 100 137.066µs, 99 of 100 156.271µs
      900 cookies: sealed within 1.978815ms, written in 194.553µs
@ENDED {"role":"cookies","zone_pid":10066,"pids":[10151,10152],"exit":"code","status":0}
   Doc-tests apiclient_cookies

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/build/apiclient-cookies/a7ec5fcf851537cf/out/apiclient_cookies-a7ec5fcf851537cf)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../../testing/native/cookie_process.rs (target/debug/build/apiclient-cookies/0e0fecc69f14db6a/out/cookie_process-0e0fecc69f14db6a)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## crypto
command: cargo test --locked -p crypto --no-fail-fast
exit: 0
seconds: 9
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
test ecdsa::ecdsa_test::verify_vectors ... ok
test rsa::rsa_test::asn1_negative_modulus ... ok
test rsa::rsa_test::bad_exponent ... ok
test rsa::rsa_test::an_operation_goes_on_from_its_words ... ok
test rsa::rsa_test::key_limits ... ok
test rsa::rsa_test::encrypt_round_trip ... ok
test rsa::rsa_test::keys_that_do_not_hold_are_refused ... ok
test rsa::rsa_test::oaep_known_answers_and_round_trips ... ok
test rsa::rsa_test::test_decrypt ... ok
test rsa::rsa_test::verify ... ok
test sha::tests::digest_test_vectors ... ok
test sha::tests::hardware_paths_agree_with_nohw ... ok
test sha::tests::sha1_transform_is_one_compression ... ok
test rsa::rsa_test::keys_are_generated ... ok
test vectors::boringssl_ed25519 ... ignored, needs CRYPTO_VECTORS; testing/net_stack_vectors.sh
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
test sha::tests::split_updates_agree ... ok
test ecdsa::ecdsa_test::sign_vectors ... ok
test ec::ec_test::scalar_base_mult ... ok

test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.15s

   Doc-tests crypto

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```
ran:
```
     Running unittests src/lib.rs (target/debug/build/crypto/3ae43a0ebacbf5eb/out/crypto-3ae43a0ebacbf5eb)
test result: ok. 80 passed; 0 failed; 20 ignored; 0 measured; 0 filtered out; finished in 1.15s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## hostile engine
command: cargo run --locked -p apiclient-sandbox --example hostile_engine
exit: 0
seconds: 4
```
   Compiling apiclient-sandbox v0.0.0 (/home/runner/work/APIClient/APIClient/host/sandbox)
    Finished `dev` profile [optimized] target(s) in 0.60s
     Running `target/debug/examples/hostile_engine`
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
a user namespace of its own	Terminated(31)	done	holds
an io_uring	Terminated(31)	done	holds
a userfaultfd	Terminated(31)	done	holds
a key kept in the kernel	Terminated(31)	done	holds
more memory than its limit	refused 12	done	holds
a descriptor besides its channel and /dev/null	refused: none is open	done	holds
every system call the list leaves out	998 of 998 ended it []	done	holds
the listed calls with what they are refused	50 of 50 ended it []	done	holds
numbers past the sweep, which the filter's one last rule ends, and the x32 table's	59 of 59 ended it []	done	holds
the 32-bit table	1 of 1 ended it []	done	holds
memory merged with other processes'	("refused 1", Code(0))	the advice the engine's own allocator gives	holds
the two calls the kernel lets past every filter	[("", Terminated(4)), ("refused 71", Code(0))] on Linux 7.0.0-1024-azure	none: only a probe's trampoline makes them	holds
```
ran:
```
     Running `target/debug/examples/hostile_engine`
```

## renderer process
command: bash -c cargo build --locked -p apiclient-host -p apiclient-net-process \
  && cargo test --locked -p apiclient-renderer-process
exit: 0
seconds: 278
```
test layers::tests::a_frame_of_another_renderer_is_a_layer_of_its_own ... ok
test images::tests::a_picture_is_turned_as_its_file_says ... ok
test layers::tests::a_group_with_a_frame_is_as_many_layers ... ok
test layers::tests::what_scrolls_and_what_turns_have_layers_of_their_own ... ok
test layers::tests::what_is_too_much_for_the_window_is_drawn_into_one_picture ... ok
test layers::tests::what_stands_still_is_a_layer_of_its_own ... ok
test sockets::tests::a_long_message_waits_for_room ... ok
test images::tests::a_file_that_was_made_has_its_pixels ... ok
test vectors::tests::a_drawing_stands_in_the_place_of_its_image ... ok
test vectors::tests::a_fragment_names_what_is_seen ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

     Running unittests src/main.rs (target/debug/build/apiclient-renderer-process/098f09636d7c6707/out/apiclient_renderer_process-098f09636d7c6707)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running ../testing/native/changed_words.rs (target/debug/build/apiclient-renderer-process/3f23d819efb42f36/out/changed_words-3f23d819efb42f36)
60 runs from the seed 1 on, 0 failed
     Running ../testing/native/renderer_process.rs (target/debug/build/apiclient-renderer-process/5ffe064c617bec75/out/renderer_process-5ffe064c617bec75)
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
     Running unittests src/lib.rs (target/debug/build/apiclient-renderer-process/eaa1e387c236da76/out/apiclient_renderer_process-eaa1e387c236da76)
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
     Running unittests src/main.rs (target/debug/build/apiclient-renderer-process/098f09636d7c6707/out/apiclient_renderer_process-098f09636d7c6707)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running ../testing/native/changed_words.rs (target/debug/build/apiclient-renderer-process/3f23d819efb42f36/out/changed_words-3f23d819efb42f36)
     Running ../testing/native/renderer_process.rs (target/debug/build/apiclient-renderer-process/5ffe064c617bec75/out/renderer_process-5ffe064c617bec75)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## page alone
command: bash -c node tools/host_build.mjs dev && node testing/page_alone_native.mjs --host out/apiclient-host
exit: 0
seconds: 69
```
[host-build] cargo build -p apiclient-host -p apiclient-net-process -p apiclient-renderer-process
   Compiling apiclient-renderer-process v0.0.0 (/home/runner/work/APIClient/APIClient/renderer_process)
   Compiling apiclient-host v0.0.0 (/home/runner/work/APIClient/APIClient/host)
   Compiling apiclient-net-process v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_process)
    Finished `dev` profile [optimized] target(s) in 40.12s
/home/runner/work/APIClient/APIClient/out/apiclient-host
/home/runner/work/APIClient/APIClient/out/apiclient-net-process
/home/runner/work/APIClient/APIClient/out/apiclient-renderer-process
  PASS the page is shown and scrolled while the solver works (0 killed, gone: none, colour 00c800, status 0)
  PASS the solver finds what a reply of the visit leads to, and the server is asked once (1 asked)
  PASS the solver yields to the page ({"visit":0,"solver":-5})
  PASS with the solver killed, the page is still there (1 killed, gone: SOLVERGONE, colour 00c800, status 0)
  PASS with the page killed, the window says so and the solver goes on (1 killed, gone: PAGEGONE, colour ffffff, status 0)
```

red steps: 0
