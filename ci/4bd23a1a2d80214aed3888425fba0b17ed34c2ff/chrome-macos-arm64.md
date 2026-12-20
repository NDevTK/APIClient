# followed Chrome on Darwin
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: 4bd23a1a2d80214aed3888425fba0b17ed34c2ff
run: https://github.com/NDevTK/APIClient/actions/runs/50641393851 attempt 1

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
seconds: 7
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
exit: 0
seconds: 11
```
accounts.google.com	1,65	udp
cdn.cookielaw.org	1,65	udp
clients2.google.com	1,65	udp
cloudflare.com	1,65	udp
content-autofill.googleapis.com	1,65	udp
crypto.cloudflare.com	1,65	udp
example.com	1,65	udp
imagedelivery.net	1,65	udp
ot.www.cloudflare.com	1,65	udp
research.cloudflare.com	1,65	udp
static.cloudflareinsights.com	1,65	udp
update.googleapis.com	1,65	udp
www.cloudflare.com	1,65	udp
www.google.com	1,65	udp
www.googletagmanager.com	1,65	udp
system tasks	0
dns tasks	24
```

red steps: 0
