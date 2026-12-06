# followed Chrome on Linux
runner: Linux X64 (ubuntu26 20261129.15.1)
revision: a57167ad8ba634fc787db9d0433b24a0cf3c714f
run: https://github.com/NDevTK/APIClient/actions/runs/47589576314 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 0
```
OpenSSL 3.5.5 27 Jan 2026 (Library: OpenSSL 3.5.5 27 Jan 2026)
v22.23.5
```

## chrome for testing 155.0.8059.84 linux64
command: bash -c curl -sSfL -o "$1/c.zip" \
  "https://storage.googleapis.com/chrome-for-testing-public/$2/$3/chrome-$3.zip" && unzip -q -o "$1/c.zip" -d "$1" \
  && test -x "$1/$4" - /home/runner/work/_temp/chrome-for-testing 155.0.8059.84 linux64 chrome-linux64/chrome
exit: 0
seconds: 5
```
```

## capture
command: node testing/wire_capture.mjs --chrome /home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome /home/runner/work/_temp/capture/chrome-linux-x64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 0
seconds: 12
```
```

## platform row
command: node testing/followed_platform_row.mjs /home/runner/work/_temp/capture/chrome-linux-x64.jsonl
exit: 0
seconds: 0
```
{
  "linux-x86_64": {
    "userAgent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36",
    "platform": "Linux x86_64",
    "uaPlatform": "Linux",
    "platformVersion": "",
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
