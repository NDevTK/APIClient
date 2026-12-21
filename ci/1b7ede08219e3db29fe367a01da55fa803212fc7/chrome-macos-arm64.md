# followed Chrome on Darwin
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: 1b7ede08219e3db29fe367a01da55fa803212fc7
run: https://github.com/NDevTK/APIClient/actions/runs/50909229525 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 0
```
OpenSSL 3.5.10 1 Dec 2026 (Library: OpenSSL 3.5.10 1 Dec 2026)
v22.24.0
```

## chrome for testing
command: bash -c testing/ci/chrome_for_testing.sh "$1" > "$1.path" && cat "$1.path" - /Users/runner/work/_temp/chrome-for-testing
exit: 0
seconds: 9
```
/Users/runner/work/_temp/chrome-for-testing/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing
```

## capture
command: node testing/wire_capture.mjs --chrome /Users/runner/work/_temp/chrome-for-testing/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing /Users/runner/work/_temp/capture/chrome-macos-arm64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 0
seconds: 20
```
Chrome's first connection came 7504 ms after its launch
```

## platform row
command: node testing/followed_platform_row.mjs /Users/runner/work/_temp/capture/chrome-macos-arm64.jsonl
exit: 0
seconds: 0
```
{
  "macos-arm64": {
    "userAgent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36",
    "platform": "MacIntel",
    "uaPlatform": "macOS",
    "platformVersion": "26.7.3",
    "architecture": "arm",
    "bitness": "64",
    "model": "",
    "mobile": false,
    "formFactors": [
      "Desktop"
    ],
    "wow64": false
  }
}
vendor: "Google Inc."
```

## dns queries
command: node testing/dns_query_capture.mjs --chrome /Users/runner/work/_temp/chrome-for-testing/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing https://example.com/ https://cloudflare.com/ https://crypto.cloudflare.com/
exit: 1
seconds: 44
```
https://example.com/: the first NetLog event came 1013 ms after the launch
https://cloudflare.com/: the first NetLog event came 1214 ms after the launch
<anonymous_script>:1
]}
^

SyntaxError: Unexpected token ']', "]}" is not valid JSON
    at JSON.parse (<anonymous>)
    at capture (file:///Users/runner/work/APIClient/APIClient/testing/dns_query_capture.mjs:47:56)
    at async file:///Users/runner/work/APIClient/APIClient/testing/dns_query_capture.mjs:93:18

Node.js v22.24.0
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 1
