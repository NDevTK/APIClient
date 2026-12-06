# followed Chrome on Darwin
runner: macOS ARM64 (macos26 20261130.0538.1)
revision: 8ae6253d6039d2887551efcbcb07f373163f33b2
run: https://github.com/NDevTK/APIClient/actions/runs/47589408701 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 0
```
OpenSSL 3.5.9 29 Sep 2026 (Library: OpenSSL 3.5.9 29 Sep 2026)
v22.23.5
```

## chrome for testing 155.0.8059.84 mac-arm64
command: bash -c curl -sSfL -o "$1/c.zip" \
  "https://storage.googleapis.com/chrome-for-testing-public/$2/$3/chrome-$3.zip" && unzip -q -o "$1/c.zip" -d "$1" \
  && test -x "$1/$4" - /Users/runner/work/_temp/chrome-for-testing 155.0.8059.84 mac-arm64 chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing
exit: 0
seconds: 8
```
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
