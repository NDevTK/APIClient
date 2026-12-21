# followed Chrome on Darwin
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: 85da52063634ed682160b7a24c6bae4b81f5cdd0
run: https://github.com/NDevTK/APIClient/actions/runs/50904906987 attempt 1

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
seconds: 6
```
/Users/runner/work/_temp/chrome-for-testing/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing
```

## capture
command: node testing/wire_capture.mjs --chrome /Users/runner/work/_temp/chrome-for-testing/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing /Users/runner/work/_temp/capture/chrome-macos-arm64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 0
seconds: 13
```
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
seconds: 61
```
https://example.com/: Chrome's NetLog holds no events array (0 bytes written in 20000 ms)
https://cloudflare.com/: Chrome's NetLog holds no events array (0 bytes written in 20000 ms)
accounts.google.com	1,65	udp
android.clients.google.com	1,65	udp
assets.unicorn.studio	1,65	udp
clients2.google.com	1,65	udp
crypto.cloudflare.com	1,65	udp
mtalk.google.com	1	udp
research.cloudflare.com	1,65	udp
static.cloudflareinsights.com	1,65	udp
update.googleapis.com	1,65	udp
www.google.com	1,65	udp
system tasks	0
dns tasks	10
2 of 3 addresses left no NetLog events, so their lookups were not measured
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 1
