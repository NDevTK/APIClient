# Chrome 155.0.8059.84 on Linux
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 25017e75850f506588ec53e9129d8312bc02aad0
run: https://github.com/NDevTK/APIClient/actions/runs/50930509549 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 0
```
OpenSSL 3.5.5 27 Jan 2026 (Library: OpenSSL 3.5.5 27 Jan 2026)
v22.24.0
```

## chrome for testing 155.0.8059.84
command: bash -c testing/ci/chrome_for_testing.sh "$1.$2" "$2" > "$1.$2.path" && cat "$1.$2.path" - /home/runner/work/_temp/chrome-for-testing 155.0.8059.84
exit: 0
seconds: 4
```
/home/runner/work/_temp/chrome-for-testing.155.0.8059.84/chrome-linux64/chrome
```

## capture
command: node testing/wire_capture.mjs --chrome /home/runner/work/_temp/chrome-for-testing.155.0.8059.84/chrome-linux64/chrome /home/runner/work/_temp/capture/chrome-linux-x64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 0
seconds: 15
```
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
Chrome's first request came 1807 ms after its launch
```

## platform row
command: node testing/followed_platform_row.mjs /home/runner/work/_temp/capture/chrome-linux-x64.jsonl 155.0.8059.84
exit: 0
seconds: 0
```
{
  "fullVersion": "155.0.8059.84",
  "brands": [
    {
      "brand": "Chromium",
      "version": "155",
      "fullVersion": "155.0.8059.84"
    },
    {
      "brand": "Not(A:Brand",
      "version": "24",
      "fullVersion": "24.0.0.0"
    }
  ],
  "platforms": {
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
}
vendor: "Google Inc."
```

## dns queries
command: node testing/dns_query_capture.mjs --chrome /home/runner/work/_temp/chrome-for-testing.155.0.8059.84/chrome-linux64/chrome https://example.com/ https://cloudflare.com/ https://crypto.cloudflare.com/
exit: 1
seconds: 63
```
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
https://example.com/: the first NetLog event came 498 ms after the launch
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
https://cloudflare.com/: the first NetLog event came 406 ms after the launch
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
https://crypto.cloudflare.com/: the first NetLog event came 403 ms after the launch
<anonymous_script>:7302
{"phase":2,"source":{"id":5,"start_time":"126846","type":39},"time":"147048","type":564}]]}
                                                                                         ^

SyntaxError: Expected ',' or '}' after property value in JSON at position 1637750 (line 7302 column 90)
    at JSON.parse (<anonymous>)
    at capture (file:///home/runner/work/APIClient/APIClient/testing/dns_query_capture.mjs:47:56)
    at async file:///home/runner/work/APIClient/APIClient/testing/dns_query_capture.mjs:93:18

Node.js v22.24.0
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 1
