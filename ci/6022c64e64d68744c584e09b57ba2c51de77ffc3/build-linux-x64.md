# linux build
runner: Linux X64 (ubuntu24 20261129.29.1)
revision: 6022c64e64d68744c584e09b57ba2c51de77ffc3
run: https://github.com/NDevTK/APIClient/actions/runs/47597169540 attempt 1

## toolchain
command: bash -c clang --version | head -1; engine/.work/emsdk/upstream/emscripten/emcc --version | head -1;
  rustc -vV; node --version; cmake --version | head -1; ninja --version
exit: 0
seconds: 1
```
Ubuntu clang version 18.1.3 (1ubuntu1)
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
seconds: 1489
```
   Compiling wayland-protocols-wlr v0.3.12
   Compiling apiclient-view v0.0.0 (/home/runner/work/APIClient/APIClient/host/view)
   Compiling mime_sniff v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/mime_sniff)
   Compiling public_suffix v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/public_suffix)
   Compiling ctor v0.10.1
   Compiling raw-window-handle v0.6.2
   Compiling apiclient-net v0.0.0 (/home/runner/work/APIClient/APIClient/host/net)
   Compiling bytemuck v1.25.2
   Compiling tiny-xlib v0.2.5
   Compiling smithay-client-toolkit v0.19.2
   Compiling wasmtime-internal-cranelift v51.0.0
   Compiling ahash v0.8.15
   Compiling idna v1.1.0
   Compiling rayon v1.12.0
   Compiling x11-dl v2.21.0
   Compiling zmij v1.0.23
   Compiling xkbcommon-dl v0.4.2
   Compiling form_urlencoded v1.2.3
   Compiling wayland-protocols-plasma v0.3.12
   Compiling memfd v0.6.6
   Compiling wasmtime-internal-jit-icache-coherence v51.0.0
   Compiling apiclient-engine v0.0.0 (/home/runner/work/APIClient/APIClient/host/engine)
   Compiling http_cache v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/http_cache)
   Compiling apiclient-compositor v0.0.0 (/home/runner/work/APIClient/APIClient/host/compositor)
   Compiling fastrand v2.5.0
   Compiling apiclient-zone v0.0.0 (/home/runner/work/APIClient/APIClient/host/zone)
   Compiling smol_str v0.2.2
   Compiling cookie_jar v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/cookie_jar)
   Compiling itoa v1.0.19
   Compiling apiclient-window v0.0.0 (/home/runner/work/APIClient/APIClient/host/window)
   Compiling fetch_metadata v0.0.0 (/home/runner/work/APIClient/APIClient/host/modules/fetch_metadata)
   Compiling dpi v0.1.2
   Compiling winit v0.30.12
   Compiling serde_json v1.0.154
   Compiling softbuffer v0.4.8
   Compiling wasmtime v51.0.0
   Compiling ref-cast v1.0.27
   Compiling url v2.5.8
   Compiling apiclient-host v0.0.0 (/home/runner/work/APIClient/APIClient/host)
   Compiling base64 v0.22.1
   Compiling base64 v0.23.1
   Compiling apiclient-net-process v0.0.0 (/home/runner/work/APIClient/APIClient/host/net_process)
   Compiling sfv v0.16.1
    Finished `release` profile [optimized + debuginfo] target(s) in 3m 42s
[native-host] OK -> /home/runner/work/APIClient/APIClient/engine/host/out/apiclient-host and /home/runner/work/APIClient/APIClient/engine/host/out/apiclient-net-process (release, revision b8fcb64cc9e9b73ab33cb62553dba2b34ae1789fafc98262b4ae875fb22febd7)
[icu] building native 0ae9f2cecb08a65a76f3328be25e621d from 6ebb40c594776cc2c21ea14df85a2a89a328b364 (Chromium 155.0.8059.84) in /home/runner/work/APIClient/APIClient/engine/.work/icu-work-0ae9f2cecb08a65a76f3328be25e621d.3075
[icu] icuuc: 202 sources, 4 at a time
[icu] icui18n: 254 sources, 4 at a time
[icu] native 0ae9f2cecb08a65a76f3328be25e621d -> /home/runner/work/APIClient/APIClient/engine/.work/obj/.pins-3075@6a1f7bd0.12476/icu-0ae9f2cecb08a65a76f3328be25e621d
[icu-binding] native 1 unit(s) -> /home/runner/work/APIClient/APIClient/engine/.work/obj/.pins-3075@6a1f7bd0.12476/icubind-415e33a74ba2437ebc297623cb8f33a9
[wuffs] building native e7617ce23defc731550d8e4962da4c3f from 7411f488fe2e2c205c3d3b3d28638b7356522930 (Chromium 155.0.8059.84) in /home/runner/work/APIClient/APIClient/engine/.work/wuffs-work-e7617ce23defc731550d8e4962da4c3f.3075
[wuffs] native e7617ce23defc731550d8e4962da4c3f -> /home/runner/work/APIClient/APIClient/engine/.work/obj/.pins-3075@6a1f7bd0.12476/wuffs-e7617ce23defc731550d8e4962da4c3f
[libwebp] building native 4f344ce96c1a1fab2318f61417697806 from b43b2caa710c0c997c066cb32c7fea1391fad70a (Chromium 155.0.8059.84) in /home/runner/work/APIClient/APIClient/engine/.work/libwebp-work-4f344ce96c1a1fab2318f61417697806.3075
[libwebp] 80 sources
[libwebp] native 4f344ce96c1a1fab2318f61417697806 -> /home/runner/work/APIClient/APIClient/engine/.work/obj/.pins-3075@6a1f7bd0.12476/libwebp-4f344ce96c1a1fab2318f61417697806
[harfbuzz] building native d68360c6a90f0b49f6fb1621a6fd8fbe from f5efbbef3841bdcdc6427bde7c2971f62ac8c8f1 (Chromium 155.0.8059.84) in /home/runner/work/APIClient/APIClient/engine/.work/harfbuzz-work-d68360c6a90f0b49f6fb1621a6fd8fbe.3075
[harfbuzz] 68 sources, 3 at a time
[harfbuzz] native d68360c6a90f0b49f6fb1621a6fd8fbe -> /home/runner/work/APIClient/APIClient/engine/.work/obj/.pins-3075@6a1f7bd0.12476/harfbuzz-d68360c6a90f0b49f6fb1621a6fd8fbe
[libjpeg_turbo] building native 0629085311c14acad34bf350562893d3 from 640f254ad0fa03f6b1f29f89b7dd9366f2f6e533 (Chromium 155.0.8059.84) in /home/runner/work/APIClient/APIClient/engine/.work/libjpeg-turbo-work-0629085311c14acad34bf350562893d3.3075
[libjpeg_turbo] 98 sources
[libjpeg_turbo] native 0629085311c14acad34bf350562893d3 -> /home/runner/work/APIClient/APIClient/engine/.work/obj/.pins-3075@6a1f7bd0.12476/libjpeg-turbo-0629085311c14acad34bf350562893d3
[zlib] building native 3875cc77574ddac5e6949a468b203344 from third_party/zlib tree dfd162a7c62be8b0fa676ed3c64bcccbc04e3350 (Chromium 155.0.8059.84)
[zlib] native 3875cc77574ddac5e6949a468b203344 -> /home/runner/work/APIClient/APIClient/engine/.work/obj/.pins-3075@6a1f7bd0.12476/zlib-3875cc77574ddac5e6949a468b203344
[libpng] building native 26297ed8f44330fbd027243127533683 from third_party/libpng tree 0320e4adc5fbeef17819952156df3275ad5e5af7 (Chromium 155.0.8059.84)
[libpng] native 26297ed8f44330fbd027243127533683 -> /home/runner/work/APIClient/APIClient/engine/.work/obj/.pins-3075@6a1f7bd0.12476/libpng-26297ed8f44330fbd027243127533683
[skcms] building native 2ec4ca72b1426179e66ea7da6e2c82d4 from modules/skcms tree 21cdd4d14bb49a40ca286e930a3041ce6008c40d (Skia 29ed1e87a0a50f3d8347e988842d9d59e7573efa, Chromium 155.0.8059.84)
[skcms] native 2ec4ca72b1426179e66ea7da6e2c82d4 -> /home/runner/work/APIClient/APIClient/engine/.work/obj/.pins-3075@6a1f7bd0.12476/skcms-2ec4ca72b1426179e66ea7da6e2c82d4
[build] clang: 849 sources, 849 to compile [identity 23 ms over 0 distinct input(s) named by the records THIS scan read]
[build] OK -> /home/runner/work/APIClient/APIClient/engine/host/out/qjs-native-none-release (head 6022c64e64d68744c584e09b57ba2c51de77ffc3, clean cone, release asserts; both entries: the fixture, and `--abi` over the shipped qjs_* ABI)
[rev] engine 6022c64e (HEAD)
[rev] the compiled cone (engine/host, engine/qjs, engine/build.mjs, engine/build_targets.mjs, engine/stage_report.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the tree did not move under this build
[build] ── stages ──
[build]   renderer ABI list           [PASS     ]  source       PASS
[build]   smoke link                  [PASS     ]  wasm         PASS
[build]   production ABI link         [PASS     ]  wasm         PASS
[build]   native host (release)       [PASS     ]  wasm         PASS
[build]   native link (none-release)  [PASS     ]  native       PASS
[build] BUILD CLEAN — 0 DEFECT, 0 NOT ASKED, 0 CENSUS, 0 TERMINAL of 5 stage(s) — 5 PASS [verdict from the source + wasm + native stage(s)]
[objstore] prune /home/runner/work/APIClient/APIClient/engine/.work/obj: 342 MB -> 342 MB on disk (cap 3072 MB); evicted 0 of 3415 names; 0 pinned by live builds, 0 kept for a legacy build; removed 0 dead pin dir(s) and 0 dead temporaries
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
    throw new Error("the installed module is not this revision's clean release build"); /home/runner/work/APIClient/APIClient/engine/host/out/abi/qjs.mjs.build.json 6022c64e64d68744c584e09b57ba2c51de77ffc3
exit: 0
seconds: 0
```
{"head":"6022c64e64d68744c584e09b57ba2c51de77ffc3","branch":"HEAD","assertRegime":"release","environment":{"defaultLocale":"en-US","systemTimeZone":"UTC","intlHost":{"host":"icu4c","icu":"78.2","cldr":"48.0","tz":"2026c"}},"dirty":[],"unasked":[],"cone":["engine/host","engine/qjs","engine/lexbor"],"at":"2026-12-06T02:23:57.554Z"}
```

## copy
command: cp engine/host/out/abi/qjs.wasm engine/host/out/abi/qjs.mjs.build.json engine/host/out/apiclient-host engine/host/out/apiclient-net-process /home/runner/work/_temp/built/
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-host apiclient-host b8fcb64cc9e9b73ab33cb62553dba2b34ae1789fafc98262b4ae875fb22febd7
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-net-process apiclient-net-process b8fcb64cc9e9b73ab33cb62553dba2b34ae1789fafc98262b4ae875fb22febd7
exit: 0
seconds: 0
```
```

## sandbox selftest
command: /home/runner/work/_temp/built/apiclient-host --sandbox-selftest
exit: 0
seconds: 0
```
@PROCESS {"role":"engine","zone_pid":24424,"pids":[24426,24427]}
@ENDED {"role":"engine","zone_pid":24424,"pids":[24426,24427],"exit":"code","status":0}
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
