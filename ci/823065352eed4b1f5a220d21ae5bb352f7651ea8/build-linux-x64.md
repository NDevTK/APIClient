# linux build
runner: Linux X64 (ubuntu24 20261129.29.1)
revision: 823065352eed4b1f5a220d21ae5bb352f7651ea8
run: https://github.com/NDevTK/APIClient/actions/runs/51098956617 attempt 1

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
seconds: 646
```
   Compiling apiclient-net-stack v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_stack)
   Compiling slab v0.4.12
   Compiling calloop v0.13.0
   Compiling tracing v0.1.44
   Compiling wasmtime-environ v51.0.0
   Compiling chacha20poly1305 v0.11.0
   Compiling aes-gcm v0.11.1
   Compiling crossbeam-deque v0.8.8
   Compiling p256 v0.14.0
   Compiling p384 v0.14.0
   Compiling p521 v0.14.0
   Compiling gethostname v1.1.0
   Compiling memmap2 v0.9.12
   Compiling base64 v0.22.1
   Compiling x11rb-protocol v0.13.2
   Compiling xkeysym v0.2.1
   Compiling xcursor v0.3.11
   Compiling cursor-icon v1.2.0
   Compiling wayland-csd-frame v0.3.0
   Compiling wayland-cursor v0.31.14
   Compiling cranelift-frontend v0.138.0
   Compiling cranelift-native v0.138.0
   Compiling wasmtime-internal-unwinder v51.0.0
   Compiling x11rb v0.13.2
   Compiling rayon-core v1.13.0
   Compiling zerocopy v0.8.66
   Compiling wayland-protocols-wlr v0.3.12
   Compiling calloop-wayland-source v0.3.0
   Compiling itertools v0.14.0
   Compiling bytemuck v1.25.2
   Compiling raw-window-handle v0.6.2
   Compiling ctor v0.10.1
   Compiling apiclient-view v0.0.0 (/home/runner/work/APIClient/APIClient/host/view)
   Compiling mime_sniff v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/mime_sniff)
   Compiling apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
   Compiling tiny-xlib v0.2.5
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling smithay-client-toolkit v0.19.2
   Compiling ahash v0.8.15
   Compiling rayon v1.12.0
   Compiling x11-dl v2.21.0
   Compiling zmij v1.0.23
   Compiling xkbcommon-dl v0.4.2
   Compiling wayland-protocols-plasma v0.3.12
   Compiling form_urlencoded v1.2.3
   Compiling memfd v0.6.6
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling cookie_jar v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling http_cache v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling apiclient-window v0.0.0 (/home/runner/work/APIClient/APIClient/host/window)
   Compiling apiclient-zone v0.0.0 (/home/runner/work/APIClient/APIClient/host/zone)
   Compiling itoa v1.0.19
   Compiling fetch_metadata v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling apiclient-engine v0.0.0 (/home/runner/work/APIClient/APIClient/host/engine)
   Compiling apiclient-compositor v0.0.0 (/home/runner/work/APIClient/APIClient/host/compositor)
   Compiling fastrand v2.5.0
   Compiling dpi v0.1.2
   Compiling smol_str v0.2.2
   Compiling winit v0.30.12
   Compiling softbuffer v0.4.8
   Compiling serde_json v1.0.154
   Compiling wasmtime v51.0.0
   Compiling ref-cast v1.0.27
   Compiling url v2.5.8
   Compiling base64 v0.23.1
   Compiling apiclient-host v0.0.0 (/home/runner/work/APIClient/APIClient/host)
   Compiling apiclient-net-process v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_process)
   Compiling sfv v0.16.1
    Finished `release` profile [optimized + debuginfo] target(s) in 3m 39s
[native-host] OK -> /home/runner/work/APIClient/APIClient/engine/host/out/apiclient-host and /home/runner/work/APIClient/APIClient/engine/host/out/apiclient-net-process (release, revision e77e23f08ec24355527ee17bf27c4769cae7a14f5cdd7ed193942bb22a39b8eb)
[rev] engine 82306535 (HEAD)
[rev] the compiled cone (engine/host, engine/qjs, engine/build.mjs, engine/build_targets.mjs, engine/stage_report.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the tree did not move under this build
[build] ── stages ──
[build]   renderer ABI list      [PASS     ]  source       PASS
[build]   smoke link             [PASS     ]  wasm         PASS
[build]   production ABI link    [PASS     ]  wasm         PASS
[build]   native host (release)  [PASS     ]  wasm         PASS
[build] BUILD CLEAN — 0 DEFECT, 0 NOT ASKED, 0 CENSUS, 0 TERMINAL of 4 stage(s) — 4 PASS [verdict from the source + wasm stage(s)]
[objstore] prune /home/runner/work/APIClient/APIClient/engine/.work/obj: 155 MB -> 155 MB on disk (cap 3072 MB); evicted 0 of 3411 names; 0 pinned by live builds, 0 kept for a legacy build; removed 0 dead pin dir(s) and 0 dead temporaries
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
    throw new Error("the installed module is not this revision's clean release build"); /home/runner/work/APIClient/APIClient/engine/host/out/abi/qjs.mjs.build.json 823065352eed4b1f5a220d21ae5bb352f7651ea8
exit: 0
seconds: 0
```
{"head":"823065352eed4b1f5a220d21ae5bb352f7651ea8","branch":"HEAD","assertRegime":"release","environment":{"defaultLocale":"en-US","systemTimeZone":"UTC","intlHost":{"host":"icu4c","icu":"78.2","cldr":"48.0","tz":"2026f"}},"dirty":[],"unasked":[],"cone":["engine/host","engine/qjs","engine/lexbor"],"at":"2026-12-22T15:49:07.892Z"}
```

## copy
command: cp engine/host/out/abi/qjs.wasm engine/host/out/abi/qjs.mjs.build.json engine/host/out/apiclient-host engine/host/out/apiclient-net-process /home/runner/work/_temp/built/
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-host apiclient-host e77e23f08ec24355527ee17bf27c4769cae7a14f5cdd7ed193942bb22a39b8eb
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-net-process apiclient-net-process e77e23f08ec24355527ee17bf27c4769cae7a14f5cdd7ed193942bb22a39b8eb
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
@PROCESS {"role":"engine","zone_pid":18569,"pids":[18573,18574]}
@ENDED {"role":"engine","zone_pid":18569,"pids":[18573,18574],"exit":"code","status":0}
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
