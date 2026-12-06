# apiclient-macos-arm64-8ae6253d6039 on https://example.com/
runner: macOS ARM64 (macos26 20261130.0538.1)
revision: 8ae6253d6039d2887551efcbcb07f373163f33b2
run: https://github.com/NDevTK/APIClient/actions/runs/47589408701 attempt 1

## package
command: bash -c cd "$1" && sha256sum -c SHA256SUMS - /Users/runner/work/_temp/apiclient-macos-arm64-8ae6253d6039
exit: 1
seconds: 0
```
sha256sum:  SHA256SUMS.tmp: No such file or directory
apiclient-host: OK
apiclient-net-process: OK
chrome-root-store.pem: OK
qjs.mjs.build.json: OK
qjs.wasm: OK
run.sh: OK
```
reasons:
```
```

## sandbox selftest
command: /Users/runner/work/_temp/apiclient-macos-arm64-8ae6253d6039/apiclient-host --sandbox-selftest
exit: 0
seconds: 0
```
@PROCESS {"role":"engine","zone_pid":1669,"pids":[1670]}
@ENDED {"role":"engine","zone_pid":1669,"pids":[1670],"exit":"code","status":0}
sandbox selftest: the engine role started, sealed and ended Code(0)
```

## headless run
command: bash -c judge "$1/apiclient-host$2" --engine "$1/qjs.wasm" --store "$3/store" \
  --user-data-dir "$3/headless" --net-process "$1/apiclient-net-process$2" --ca-bundle "$1/chrome-root-store.pem" \
  --seed "$4" - /Users/runner/work/_temp/apiclient-macos-arm64-8ae6253d6039  /var/folders/q2/p1t6rgxj5fj32g1dc7dmd49r0000gn/T/tmp.wtzgHeBkEh https://example.com/
exit: 1
seconds: 0
```
stopped with status 127 after at most 180 s
@RESULT lines: 0
```
reasons:
```
```

## window (run.sh)
command: bash -c APICLIENT_DATA="$2" judge "$1/run.sh" "$3" - /Users/runner/work/_temp/apiclient-macos-arm64-8ae6253d6039 /var/folders/q2/p1t6rgxj5fj32g1dc7dmd49r0000gn/T/tmp.wtzgHeBkEh/window https://example.com/
exit: 1
seconds: 0
```
stopped with status 127 after at most 180 s
@RESULT lines: 0
```
reasons:
```
```

red steps: 3
