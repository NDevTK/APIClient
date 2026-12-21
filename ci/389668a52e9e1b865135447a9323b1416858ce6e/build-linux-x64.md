# linux build
runner: Linux X64 (ubuntu24 20261129.29.1)
revision: 389668a52e9e1b865135447a9323b1416858ce6e
run: https://github.com/NDevTK/APIClient/actions/runs/50892561321 attempt 1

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
seconds: 1033
```
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:555:115: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  555 |      &(lxb_css_property_height_t) {.type = LXB_CSS_HEIGHT_AUTO, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                             ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:490:118: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  490 |      &(lxb_css_property_flex_basis_t) {.type = LXB_CSS_WIDTH_AUTO, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:487:328: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  487 |      &(lxb_css_property_flex_t) {.type = LXB_CSS_VALUE__UNDEF, .grow = {.type = LXB_CSS_FLEX_GROW__NUMBER, .number = {.num = 0, .is_float = false}}, .shrink = {.type = LXB_CSS_FLEX_SHRINK__NUMBER, .number = {.num = 1, .is_float = false}}, .basis = {.type = LXB_CSS_WIDTH_AUTO, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:433:114: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  433 |      &(lxb_css_property_bottom_t) {.type = LXB_CSS_VALUE_AUTO, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                            ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:426:246: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  426 |      &(lxb_css_property_border_top_right_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                                ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:426:140: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  426 |      &(lxb_css_property_border_top_right_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                      ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:423:245: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  423 |      &(lxb_css_property_border_top_left_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                               ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:423:139: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  423 |      &(lxb_css_property_border_top_left_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                     ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:845: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:744: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:643: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:542: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:434: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                            ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:333: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                       ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:232: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:403:131: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  403 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                             ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:382:249: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  382 |      &(lxb_css_property_border_bottom_right_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                                   ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:382:143: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  382 |      &(lxb_css_property_border_bottom_right_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                         ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:379:248: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  379 |      &(lxb_css_property_border_bottom_left_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:379:142: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  379 |      &(lxb_css_property_border_bottom_left_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                        ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:367:123: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  367 |      &(lxb_css_property_block_size_t) {.type = LXB_CSS_BLOCK_SIZE_AUTO, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                     ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:361:129: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  361 |      &(lxb_css_property_baseline_shift_t) {.type = LXB_CSS_VALUE__LENGTH, .u = {.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                           ~                                     ^~~~~~~~~~~~~~~
68 warnings generated.
66 warnings generated.
[build] OK -> /home/runner/work/APIClient/APIClient/engine/host/out/qjs-native-none-release (head 389668a52e9e1b865135447a9323b1416858ce6e, clean cone, release asserts; both entries: the fixture, and `--abi` over the shipped qjs_* ABI)
[rev] engine 389668a5 (HEAD)
[rev] the compiled cone (engine/host, engine/qjs, engine/build.mjs, engine/build_targets.mjs, engine/stage_report.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the tree did not move under this build
[build] ── stages ──
[build]   renderer ABI list           [PASS     ]  source       PASS
[build]   smoke link                  [PASS     ]  wasm         PASS
[build]   production ABI link         [PASS     ]  wasm         PASS
[build]   native host (release)       [PASS     ]  wasm         PASS
[build]   native link (none-release)  [PASS     ]  native       PASS
[build] BUILD CLEAN — 0 DEFECT, 0 NOT ASKED, 0 CENSUS, 0 TERMINAL of 5 stage(s) — 5 PASS [verdict from the source + wasm + native stage(s)]
[objstore] prune /home/runner/work/APIClient/APIClient/engine/.work/obj: 377 MB -> 377 MB on disk (cap 3072 MB); evicted 0 of 6218 names; 0 pinned by live builds, 0 kept for a legacy build; removed 0 dead pin dir(s) and 0 dead temporaries
```

## no probe feature
command: bash -c t="$(cd host && cargo tree --locked -e features -p apiclient-host \
  -p apiclient-net-process -i apiclient-sandbox)" && ! grep -F "feature \"probe\"" <<< "$t"
exit: 0
seconds: 1
```
```

## engine stamp
command: node -e 
  const s = require(process.argv[1]), head = process.argv[2];
  console.log(JSON.stringify(s));
  if (!head.startsWith(s.head) || s.assertRegime !== "release" || s.dirty.length !== 0 ||
      s.unasked.length !== 0)
    throw new Error("the installed module is not this revision's clean release build"); /home/runner/work/APIClient/APIClient/engine/host/out/abi/qjs.mjs.build.json 389668a52e9e1b865135447a9323b1416858ce6e
exit: 0
seconds: 0
```
{"head":"389668a52e9e1b865135447a9323b1416858ce6e","branch":"HEAD","assertRegime":"release","environment":{"defaultLocale":"en-US","systemTimeZone":"UTC","intlHost":{"host":"icu4c","icu":"78.2","cldr":"48.0","tz":"2026c"}},"dirty":[],"unasked":[],"cone":["engine/host","engine/qjs","engine/lexbor"],"at":"2026-12-21T20:39:55.006Z"}
```

## copy
command: cp engine/host/out/abi/qjs.wasm engine/host/out/abi/qjs.mjs.build.json engine/host/out/apiclient-host engine/host/out/apiclient-net-process /home/runner/work/_temp/built/
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-host apiclient-host 740ebd4cf5940b65eb203267a0002119c9c340be6dc8c9d9b93cb5277fd8a6a2
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-net-process apiclient-net-process 740ebd4cf5940b65eb203267a0002119c9c340be6dc8c9d9b93cb5277fd8a6a2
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
@PROCESS {"role":"engine","zone_pid":20547,"pids":[20551,20552]}
@ENDED {"role":"engine","zone_pid":20547,"pids":[20551,20552],"exit":"code","status":0}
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
