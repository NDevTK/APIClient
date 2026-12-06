# followed Chrome on Linux
runner: Linux X64 (ubuntu26 20261129.15.1)
revision: 96311c982b6b9e28d2a0dc3f238aa0eaa4a8c926
run: https://github.com/NDevTK/APIClient/actions/runs/47623418281 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 0
```
OpenSSL 3.5.5 27 Jan 2026 (Library: OpenSSL 3.5.5 27 Jan 2026)
v22.23.5
```

## chrome for testing
command: bash -c testing/ci/chrome_for_testing.sh "$1" > "$1.path" && cat "$1.path" - /home/runner/work/_temp/chrome-for-testing
exit: 0
seconds: 3
```
/home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome
```

## capture
command: node testing/wire_capture.mjs --chrome /home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome /home/runner/work/_temp/capture/chrome-linux-x64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 0
seconds: 13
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

## dns queries
command: node testing/dns_query_capture.mjs --chrome /home/runner/work/_temp/chrome-for-testing/chrome-linux64/chrome https://example.com/ https://cloudflare.com/ https://crypto.cloudflare.com/
exit: 0
seconds: 3
```
accounts.google.com	1,65	udp
assets.unicorn.studio	1,65	udp
cdn.cookielaw.org	1,65	udp
clients2.google.com	1,65	udp
cloudflare.com	1,65	udp
content-autofill.googleapis.com	1,65	udp
crypto.cloudflare.com	1,65	udp
example.com	1,65	udp
imagedelivery.net	1,65	udp
ot.www.cloudflare.com	1,65	udp
redirector.gvt1.com	1,65	udp
research.cloudflare.com	1,65	udp
rr4---sn-2op5q5-5u.gvt1.com	1,65	udp
static.cloudflareinsights.com	1,65	udp
update.googleapis.com	1,65	udp
www.cloudflare.com	1,65	udp
www.google.com	1,65	udp
www.googletagmanager.com	1,65	udp
system tasks	0
dns tasks	31
```

red steps: 0
