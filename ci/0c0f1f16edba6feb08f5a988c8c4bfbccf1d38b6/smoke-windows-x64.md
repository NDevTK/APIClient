# download on https://example.com/
runner: Windows X64 (win25-vs2026 20261129.326.1)
revision: 0c0f1f16edba6feb08f5a988c8c4bfbccf1d38b6
run: https://github.com/NDevTK/APIClient/actions/runs/47593567789 attempt 1

## package
command: bash -c cd "$1" && sha256sum -c SHA256SUMS - /d/a/_temp/download
exit: 0
seconds: 0
```
apiclient-host.exe: OK
apiclient-net-process.exe: OK
chrome-root-store.pem: OK
qjs.mjs.build.json: OK
qjs.wasm: OK
run.cmd: OK
```

## sandbox selftest
command: /d/a/_temp/download/apiclient-host.exe --sandbox-selftest
exit: 0
seconds: 0
```
@PROCESS {"role":"engine","zone_pid":3268,"pids":[6136]}
@ENDED {"role":"engine","zone_pid":3268,"pids":[6136],"exit":"code","status":0}
sandbox selftest: the engine role started, sealed and ended Code(0)
```

## headless run
command: bash -c judge "$1/apiclient-host$2" --engine "$1/qjs.wasm" --store "$3/store" \
  --user-data-dir "$3/headless" --net-process "$1/apiclient-net-process$2" --ca-bundle "$1/chrome-root-store.pem" \
  --seed "$4" - /d/a/_temp/download .exe /tmp/tmp.5BV25pDPuc https://example.com/
exit: 1
seconds: 20
```
stopped with status 1 after at most 180 s
@E {"phase":"assert","cond":"panic","at":"net_process\\src\\stack.rs:647","reason":"libcurl's global initialization failed: 2"}
@RESULT lines: 0
END {"headers":["sec-ch-ua: \"Chromium\";v=\"155\", \"Not(A:Brand\";v=\"24\"","sec-ch-ua-mobile: ?0","sec-ch-ua-platform: \"Windows\"","Accept-Language: en-US,en;q=0.9","Upgrade-Insecure-Requests: 1","User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36","Accept: text/html,application/xhtml+xml,application/xml;q=0.9,image/jxl,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7","Sec-Fetch-Site: none","Sec-Fetch-Mode: navigate","Sec-Fetch-User: ?1","Sec-Fetch-Dest: document","Accept-Encoding: gzip, deflate, br, zstd","priority: u=0, i"],"hop":0,"method":"GET","url":"https://example.com/","weight":256}
[host] the session ended: the seed https://example.com/ is a network error: the network process ended (the network process ended: Terminated(-1073740791))
```
reasons:
```
1-stopped with status 1 after at most 180 s
2:@E {"phase":"assert","cond":"panic","at":"net_process\\src\\stack.rs:647","reason":"libcurl's global initialization failed: 2"}
3-@RESULT lines: 0
4-END {"headers":["sec-ch-ua: \"Chromium\";v=\"155\", \"Not(A:Brand\";v=\"24\"","sec-ch-ua-mobile: ?0","sec-ch-ua-platform: \"Windows\"","Accept-Language: en-US,en;q=0.9","Upgrade-Insecure-Requests: 1","User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36","Accept: text/html,application/xhtml+xml,application/xml;q=0.9,image/jxl,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7","Sec-Fetch-Site: none","Sec-Fetch-Mode: navigate","Sec-Fetch-User: ?1","Sec-Fetch-Dest: document","Accept-Encoding: gzip, deflate, br, zstd","priority: u=0, i"],"hop":0,"method":"GET","url":"https://example.com/","weight":256}
5-[host] the session ended: the seed https://example.com/ is a network error: the network process ended (the network process ended: Terminated(-1073740791))
```

## window (run.cmd)
command: bash -c APICLIENT_DATA="$(cygpath -w "$2")" judge cmd.exe //c "$(cygpath -w "$1/run.cmd")" "$3" - /d/a/_temp/download /tmp/tmp.5BV25pDPuc/window https://example.com/
exit: 1
seconds: 23
```
stopped with status 1 after at most 180 s
@E {"phase":"assert","cond":"panic","at":"net_process\\src\\stack.rs:647","reason":"libcurl's global initialization failed: 2"}
@RESULT lines: 0
END {"headers":["sec-ch-ua: \"Chromium\";v=\"155\", \"Not(A:Brand\";v=\"24\"","sec-ch-ua-mobile: ?0","sec-ch-ua-platform: \"Windows\"","Accept-Language: en-US,en;q=0.9","Upgrade-Insecure-Requests: 1","User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36","Accept: text/html,application/xhtml+xml,application/xml;q=0.9,image/jxl,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7","Sec-Fetch-Site: none","Sec-Fetch-Mode: navigate","Sec-Fetch-User: ?1","Sec-Fetch-Dest: document","Accept-Encoding: gzip, deflate, br, zstd","priority: u=0, i"],"hop":0,"method":"GET","url":"https://example.com/","weight":256}
[host] the session ended: the seed https://example.com/ is a network error: the network process ended (the network process ended: Terminated(-1073740791))
```
reasons:
```
1-stopped with status 1 after at most 180 s
2:@E {"phase":"assert","cond":"panic","at":"net_process\\src\\stack.rs:647","reason":"libcurl's global initialization failed: 2"}
3-@RESULT lines: 0
4-END {"headers":["sec-ch-ua: \"Chromium\";v=\"155\", \"Not(A:Brand\";v=\"24\"","sec-ch-ua-mobile: ?0","sec-ch-ua-platform: \"Windows\"","Accept-Language: en-US,en;q=0.9","Upgrade-Insecure-Requests: 1","User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36","Accept: text/html,application/xhtml+xml,application/xml;q=0.9,image/jxl,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7","Sec-Fetch-Site: none","Sec-Fetch-Mode: navigate","Sec-Fetch-User: ?1","Sec-Fetch-Dest: document","Accept-Encoding: gzip, deflate, br, zstd","priority: u=0, i"],"hop":0,"method":"GET","url":"https://example.com/","weight":256}
5-[host] the session ended: the seed https://example.com/ is a network error: the network process ended (the network process ended: Terminated(-1073740791))
```

red steps: 2
