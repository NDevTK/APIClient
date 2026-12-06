# followed Chrome on Darwin
runner: macOS ARM64 (macos26 20261130.0538.1)
revision: df3abdb0066af589bdb3c7ee400a9d800f5a2be9
run: https://github.com/NDevTK/APIClient/actions/runs/47615793605 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 1
```
OpenSSL 3.5.9 29 Sep 2026 (Library: OpenSSL 3.5.9 29 Sep 2026)
v22.23.5
```

## chrome for testing
command: bash -c testing/ci/chrome_for_testing.sh "$1" > "$1.path" && cat "$1.path" - /Users/runner/work/_temp/chrome-for-testing
exit: 0
seconds: 5
```
/Users/runner/work/_temp/chrome-for-testing/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing
```

## capture
command: node testing/wire_capture.mjs --chrome /Users/runner/work/_temp/chrome-for-testing/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing /Users/runner/work/_temp/capture/chrome-macos-arm64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 0
seconds: 12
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
    "platformVersion": "26.7.2",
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

red steps: 0
