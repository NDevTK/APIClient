# linux build
runner: Linux X64 (ubuntu24 20261129.29.1)
revision: 96311c982b6b9e28d2a0dc3f238aa0eaa4a8c926
run: https://github.com/NDevTK/APIClient/actions/runs/47623418281 attempt 1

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
seconds: 1179
```
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:457:115: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  457 |      &(lxb_css_property_height_t) {.type = LXB_CSS_HEIGHT_AUTO, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                             ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:409:127: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  409 |      &(lxb_css_property_float_offset_t) {.type = LXB_CSS_VALUE__LENGTH, .u = {.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                         ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:384:118: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  384 |      &(lxb_css_property_flex_basis_t) {.type = LXB_CSS_WIDTH_AUTO, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:381:328: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  381 |      &(lxb_css_property_flex_t) {.type = LXB_CSS_VALUE__UNDEF, .grow = {.type = LXB_CSS_FLEX_GROW__NUMBER, .number = {.num = 0, .is_float = false}}, .shrink = {.type = LXB_CSS_FLEX_SHRINK__NUMBER, .number = {.num = 1, .is_float = false}}, .basis = {.type = LXB_CSS_WIDTH_AUTO, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:340:114: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  340 |      &(lxb_css_property_bottom_t) {.type = LXB_CSS_VALUE_AUTO, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                            ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:333:246: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  333 |      &(lxb_css_property_border_top_right_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                                ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:333:140: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  333 |      &(lxb_css_property_border_top_right_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                      ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:330:245: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  330 |      &(lxb_css_property_border_top_left_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                               ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:330:139: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  330 |      &(lxb_css_property_border_top_left_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                     ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:310:845: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  310 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:310:744: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  310 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:310:643: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  310 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:310:542: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  310 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:310:434: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  310 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                                                                                                                            ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:310:333: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  310 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                                                                                                                       ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:310:232: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  310 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:310:131: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  310 |      &(lxb_css_property_border_radius_t) {.h = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, .v = {{.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}},
      |                                                                                             ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:289:249: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  289 |      &(lxb_css_property_border_bottom_right_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                                   ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:289:143: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  289 |      &(lxb_css_property_border_bottom_right_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                         ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:286:248: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  286 |      &(lxb_css_property_border_bottom_left_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                                                                                                                                  ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:286:142: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  286 |      &(lxb_css_property_border_bottom_left_radius_t) {.h = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}, .v = {.type = LXB_CSS_VALUE__LENGTH, .u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                                        ~                                     ^~~~~~~~~~~~~~~
/home/runner/work/APIClient/APIClient/engine/lexbor/source/lexbor/css/property/res.h:271:129: warning: implicit conversion from enumeration type 'lxb_css_unit_absolute_t' to different enumeration type 'lxb_css_unit_t' [-Wenum-conversion]
  271 |      &(lxb_css_property_baseline_shift_t) {.type = LXB_CSS_VALUE__LENGTH, .u = {.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}, NULL, 0, NULL, NULL, NULL, 0},
      |                                                                                           ~                                     ^~~~~~~~~~~~~~~
54 warnings generated.
52 warnings generated.
[build] OK -> /home/runner/work/APIClient/APIClient/engine/host/out/qjs-native-none-release (head 96311c982b6b9e28d2a0dc3f238aa0eaa4a8c926, clean cone, release asserts; both entries: the fixture, and `--abi` over the shipped qjs_* ABI)
[rev] engine 96311c98 (HEAD)
[rev] the compiled cone (engine/host, engine/qjs, engine/build.mjs, engine/build_targets.mjs, engine/stage_report.mjs, engine/gate_revision.mjs) is CLEAN at that revision — this number is quotable against it
[rev] the tree did not move under this build
[build] ── stages ──
[build]   renderer ABI list           [PASS     ]  source       PASS
[build]   smoke link                  [PASS     ]  wasm         PASS
[build]   production ABI link         [PASS     ]  wasm         PASS
[build]   native host (release)       [PASS     ]  wasm         PASS
[build]   native link (none-release)  [PASS     ]  native       PASS
[build] BUILD CLEAN — 0 DEFECT, 0 NOT ASKED, 0 CENSUS, 0 TERMINAL of 5 stage(s) — 5 PASS [verdict from the source + wasm + native stage(s)]
[objstore] prune /home/runner/work/APIClient/APIClient/engine/.work/obj: 384 MB -> 384 MB on disk (cap 3072 MB); evicted 0 of 3431 names; 0 pinned by live builds, 0 kept for a legacy build; removed 0 dead pin dir(s) and 0 dead temporaries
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
    throw new Error("the installed module is not this revision's clean release build"); /home/runner/work/APIClient/APIClient/engine/host/out/abi/qjs.mjs.build.json 96311c982b6b9e28d2a0dc3f238aa0eaa4a8c926
exit: 0
seconds: 0
```
{"head":"96311c982b6b9e28d2a0dc3f238aa0eaa4a8c926","branch":"HEAD","assertRegime":"release","environment":{"defaultLocale":"en-US","systemTimeZone":"UTC","intlHost":{"host":"icu4c","icu":"78.2","cldr":"48.0","tz":"2026c"}},"dirty":[],"unasked":[],"cone":["engine/host","engine/qjs","engine/lexbor"],"at":"2026-12-06T07:40:48.686Z"}
```

## copy
command: cp engine/host/out/abi/qjs.wasm engine/host/out/abi/qjs.mjs.build.json engine/host/out/apiclient-host engine/host/out/apiclient-net-process /home/runner/work/_temp/built/
exit: 0
seconds: 0
```
```

## apiclient-host --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-host apiclient-host cb5776908a7cd0a7cbccc77d2439691dbe5fbf9a1a35d4a4cf6f1b6151dd2563
exit: 0
seconds: 0
```
```

## apiclient-net-process --version
command: bash -c [ "$("$1" --version)" = "$2 $3" ] - /home/runner/work/_temp/built/apiclient-net-process apiclient-net-process cb5776908a7cd0a7cbccc77d2439691dbe5fbf9a1a35d4a4cf6f1b6151dd2563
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
@PROCESS {"role":"engine","zone_pid":25086,"pids":[25090,25091]}
@ENDED {"role":"engine","zone_pid":25086,"pids":[25090,25091],"exit":"code","status":0}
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
