# linux build
runner: Linux X64 (ubuntu24 20261129.29.1)
revision: 1131b2f461813d4ef45dd4b04c6a1ad69f401f0a
run: https://github.com/NDevTK/APIClient/actions/runs/47589181837 attempt 1

## toolchain
command: bash -c clang --version | head -1; engine/.work/emsdk/upstream/emscripten/emcc --version | head -1;
  rustc -vV; node --version; cmake --version | head -1; ninja --version
exit: 0
seconds: 4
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

