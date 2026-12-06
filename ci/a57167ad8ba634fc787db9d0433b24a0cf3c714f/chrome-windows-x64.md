# followed Chrome on MINGW64_NT-10.0-26100
runner: Windows X64 (win25-vs2026 20261129.326.1)
revision: a57167ad8ba634fc787db9d0433b24a0cf3c714f
run: https://github.com/NDevTK/APIClient/actions/runs/47589576314 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 1
```
OpenSSL 3.5.9 29 Sep 2026 (Library: OpenSSL 3.5.9 29 Sep 2026)
v22.23.5
```

## chrome for testing 155.0.8059.84 win64
command: bash -c curl -sSfL -o "$1/c.zip" \
  "https://storage.googleapis.com/chrome-for-testing-public/$2/$3/chrome-$3.zip" && unzip -q -o "$1/c.zip" -d "$1" \
  && test -x "$1/$4" - D:\a\_temp/chrome-for-testing 155.0.8059.84 win64 chrome-win64/chrome.exe
exit: 0
seconds: 6
```
```

## capture
command: node testing/wire_capture.mjs --chrome D:\a\_temp/chrome-for-testing/chrome-win64/chrome.exe D:\a\_temp/capture/chrome-windows-x64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 0
seconds: 13
```
```

## platform row
command: node testing/followed_platform_row.mjs D:\a\_temp/capture/chrome-windows-x64.jsonl
exit: 0
seconds: 0
```
{
  "windows-x86_64": {
    "userAgent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36",
    "platform": "Win32",
    "uaPlatform": "Windows",
    "platformVersion": "19.0.0",
    "architecture": "x86",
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
