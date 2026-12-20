# followed Chrome on MINGW64_NT-10.0-26100
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: bebc9b53f649944ddbab8070a6855758130f08c9
run: https://github.com/NDevTK/APIClient/actions/runs/50675687743 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 1
```
OpenSSL 4.1.0 23 Oct 2026 (Library: OpenSSL 4.1.0 23 Oct 2026)
v22.24.0
```

## chrome for testing
command: bash -c testing/ci/chrome_for_testing.sh "$1" > "$1.path" && cat "$1.path" - D:\a\_temp/chrome-for-testing
exit: 127
seconds: 2
```
testing/ci/chrome_for_testing.sh: line 16: unzip: command not found
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## capture
command: node testing/wire_capture.mjs --chrome  D:\a\_temp/capture/chrome-windows-x64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 1
seconds: 1
```
node:child_process:571
    throw new ERR_INVALID_ARG_VALUE('file', file, 'cannot be empty');
          ^

TypeError [ERR_INVALID_ARG_VALUE]: The argument 'file' cannot be empty. Received ''
    at normalizeSpawnArguments (node:child_process:571:11)
    at spawn (node:child_process:780:13)
    at launchChrome (file:///D:/a/APIClient/APIClient/testing/chrome_launch.mjs:60:7)
    at captureChrome (file:///D:/a/APIClient/APIClient/testing/wire_capture.mjs:743:13)
    at file:///D:/a/APIClient/APIClient/testing/wire_capture.mjs:768:9 {
  code: 'ERR_INVALID_ARG_VALUE'
}

Node.js v22.24.0
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## platform row
command: node testing/followed_platform_row.mjs D:\a\_temp/capture/chrome-windows-x64.jsonl
exit: 1
seconds: 0
```
the capture holds 0 requests, no /report, no document navigation to wire.test/
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

## dns queries
command: node testing/dns_query_capture.mjs --chrome  https://example.com/ https://cloudflare.com/ https://crypto.cloudflare.com/
exit: 2
seconds: 0
```
usage: node testing/dns_query_capture.mjs --chrome <binary> [--wait <ms>] <url>...
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 4
