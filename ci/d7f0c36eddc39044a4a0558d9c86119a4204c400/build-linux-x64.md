# linux build
runner: Linux X64 (ubuntu24 20261129.29.1)
revision: d7f0c36eddc39044a4a0558d9c86119a4204c400
run: https://github.com/NDevTK/APIClient/actions/runs/51198493612 attempt 1

## toolchain
command: bash -c clang --version | head -1; llvm-ar --version | grep -m1 version;
  engine/.work/emsdk/upstream/emscripten/emcc --version | head -1; rustc -vV; node --version; cmake --version | head -1;
  ninja --version
exit: 0
seconds: 5
```
Ubuntu clang version 18.1.3 (1ubuntu1)
Ubuntu LLVM version 18.1.3
shared:INFO: (Emscripten: Running sanity checks)
emcc (Emscripten gcc/clang-like replacement + linker emulating GNU ld) 6.0.13 (e13ee988ce3d87a738dd8f3661d02223308c412a)
rustc 1.97.0 (2d8144b78 2026-07-07)
binary: rustc
commit-hash: 2d8144b7880597b6e6d3dfd63a9a9efae3f533d3
commit-date: 2026-07-07
host: x86_64-unknown-linux-gnu
release: 1.97.0
LLVM version: 22.1.6
v22.23.5
cmake version 3.31.6
1.13.2
```

## apparmor profile
command: sudo bash host/sandbox/apparmor/install.sh /home/runner/work/APIClient/APIClient/engine/host/out/** /home/runner/work/_temp/built/*
exit: 0
seconds: 0
```
```

## build
command: node engine/build.mjs release native-host
exit: 0
seconds: 668
```
   Compiling thiserror v1.0.69
   Compiling wayland-protocols v0.32.13
   Compiling chacha20 v0.10.2
   Compiling aes v0.9.4
   Compiling ctr v0.10.1
   Compiling poly1305 v0.9.1
   Compiling polling v3.11.0
   Compiling apiclient-net-stack v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_stack)
   Compiling as-raw-xcb-connection v1.0.1
   Compiling pin-project-lite v0.2.18
   Compiling percent-encoding v2.3.2
   Compiling tracing-core v0.1.36
   Compiling slab v0.4.12
   Compiling calloop v0.13.0
   Compiling tracing v0.1.44
   Compiling aes-gcm v0.11.1
   Compiling chacha20poly1305 v0.11.0
   Compiling p521 v0.14.0
   Compiling p384 v0.14.0
   Compiling p256 v0.14.0
   Compiling memmap2 v0.9.12
   Compiling gethostname v1.1.0
   Compiling base64 v0.22.1
   Compiling xkeysym v0.2.1
   Compiling x11rb-protocol v0.13.2
   Compiling xcursor v0.3.11
   Compiling cursor-icon v1.2.0
   Compiling wayland-csd-frame v0.3.0
   Compiling wayland-cursor v0.31.14
   Compiling wayland-protocols-wlr v0.3.12
   Compiling zerocopy v0.8.66
   Compiling calloop-wayland-source v0.3.0
   Compiling bytemuck v1.25.2
   Compiling apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
   Compiling ctor v0.10.1
   Compiling mime_sniff v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/mime_sniff)
   Compiling raw-window-handle v0.6.2
   Compiling apiclient-view v0.0.0 (/home/runner/work/APIClient/APIClient/host/view)
   Compiling tiny-xlib v0.2.5
   Compiling x11rb v0.13.2
   Compiling smithay-client-toolkit v0.19.2
   Compiling ahash v0.8.15
   Compiling x11-dl v2.21.0
   Compiling zmij v1.0.23
   Compiling xkbcommon-dl v0.4.2
   Compiling wayland-protocols-plasma v0.3.12
   Compiling form_urlencoded v1.2.3
   Compiling fastrand v2.5.0
   Compiling apiclient-window v0.0.0 (/home/runner/work/APIClient/APIClient/host/window)
   Compiling dpi v0.1.2
   Compiling smol_str v0.2.2
   Compiling apiclient-zone v0.0.0 (/home/runner/work/APIClient/APIClient/host/zone)
   Compiling itoa v1.0.19
   Compiling apiclient-compositor v0.0.0 (/home/runner/work/APIClient/APIClient/host/compositor)
   Compiling http_cache v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling cookie_jar v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling fetch_metadata v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling serde_json v1.0.154
   Compiling winit v0.30.12
   Compiling softbuffer v0.4.8
   Compiling ref-cast v1.0.27
   Compiling url v2.5.8
   Compiling apiclient-host v0.0.0 (/home/runner/work/APIClient/APIClient/host)
   Compiling base64 v0.23.1
   Compiling apiclient-net-process v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_process)
   Compiling sfv v0.16.1
    Finished `release` profile [optimized + debuginfo] target(s) in 1m 25s
[native-host] OK -> /home/runner/work/APIClient/APIClient/engine/host/out/apiclient-host and /home/runner/work/APIClient/APIClient/engine/host/out/apiclient-net-process (release, revision bfaa9bcab6d3120ce09345528d3309fd0c8f0f97e2311bc8e048c4a32893ab36)
[rev] engine d7f0c36e (HEAD)
[rev] the compiled cone (engine/host, engine/qjs, engine/build.mjs, engine/build_targets.mjs, engine/stage_report.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] THE DANGLING-INCLUDE AUDIT DID NOT RUN — the build could not be asked which include roots it hands the compiler, so NOTHING here says whether this revision compiles. It is not a finding about the tree; the reason is below and is usually a snapshot missing engine/.work/emsdk.
[rev]   <git grep -n -e ^[[:space:]]*#[[:space:]]*include[[:space:]]*" HEAD -- engine/host/*.c engine/host/*.h failed: >
[rev] the tree did not move under this build
[build] ── stages ──
[build]   renderer ABI list      [PASS     ]  source       PASS
[build]   smoke link             [PASS     ]  wasm         PASS
[build]   production ABI link    [PASS     ]  wasm         PASS
[build]   native host (release)  [PASS     ]  wasm         PASS
[build] BUILD CLEAN — 0 DEFECT, 0 NOT ASKED, 0 CENSUS, 0 TERMINAL of 4 stage(s) — 4 PASS [verdict from the source + wasm stage(s)]
[objstore] prune /home/runner/work/APIClient/APIClient/engine/.work/obj: 278 MB -> 278 MB on disk (cap 3072 MB); evicted 0 of 3616 names; 0 pinned by live builds, 0 kept for a legacy build; removed 0 dead pin dir(s) and 0 dead temporaries
```

## no probe feature
command: bash -c t="$(cd host && cargo tree --locked -e features -p apiclient-host \
  -p apiclient-net-process -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"
exit: 0
seconds: 0
```
```

## engine stamp
command: node -e 
  const s = require(process.argv[1]), head = process.argv[2];
  console.log(JSON.stringify(s));
  if (!head.startsWith(s.head) || s.assertRegime !== "release" || s.dirty.length !== 0 ||
      s.unasked.length !== 0)
    throw new Error("the installed module is not this revision's clean release build"); /home/runner/work/APIClient/APIClient/engine/host/out/abi/qjs.mjs.build.json d7f0c36eddc39044a4a0558d9c86119a4204c400
exit: 0
seconds: 0
```
{"head":"d7f0c36eddc39044a4a0558d9c86119a4204c400","branch":"HEAD","assertRegime":"release","environment":{"defaultLocale":"en-US","systemTimeZone":"UTC","intlHost":{"host":"icu4c","icu":"78.2","cldr":"48.0","tz":"2026f"}},"dirty":[],"unasked":[],"cone":["engine/host","engine/qjs","engine/lexbor"],"at":"2026-12-22T23:39:27.297Z"}
```

## copy
command: cp engine/host/out/abi/qjs.wasm engine/host/out/abi/qjs.cwasm engine/host/out/abi/qjs.mjs.build.json engine/host/out/apiclient-host engine/host/out/apiclient-net-process /home/runner/work/_temp/built/
exit: 0
seconds: 1
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-host apiclient-host bfaa9bcab6d3120ce09345528d3309fd0c8f0f97e2311bc8e048c4a32893ab36
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-net-process apiclient-net-process bfaa9bcab6d3120ce09345528d3309fd0c8f0f97e2311bc8e048c4a32893ab36
exit: 0
seconds: 0
```
```

## sandbox selftest
command: /home/runner/work/_temp/built/apiclient-host --sandbox-selftest --net-process /home/runner/work/_temp/built/apiclient-net-process
exit: 0
seconds: 0
```
sandbox selftest: network role: socket=1 lookup=Uncategorized | zone socket and lookup of example.com: ok | Code(0) | holds
@PROCESS {"role":"engine","zone_pid":18898,"pids":[18902,18903]}
@ENDED {"role":"engine","zone_pid":18898,"pids":[18902,18903],"exit":"code","status":0}
sandbox selftest: the engine role started, sealed and ended Code(0)
```

## glibc floor
command: bash -c objdump -T "$@" | grep -o "GLIBC_[0-9.]*" | sort -u -V | tail -1 - /home/runner/work/_temp/built/apiclient-host /home/runner/work/_temp/built/apiclient-net-process
exit: 0
seconds: 0
```
GLIBC_2.39
```

red steps: 0
