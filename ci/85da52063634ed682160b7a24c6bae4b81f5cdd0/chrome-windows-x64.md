# followed Chrome on MINGW64_NT-10.0-26100
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: 85da52063634ed682160b7a24c6bae4b81f5cdd0
run: https://github.com/NDevTK/APIClient/actions/runs/50904906987 attempt 1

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
exit: 0
seconds: 3
```
D:\a\_temp/chrome-for-testing/chrome-win64/chrome.exe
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

## dns queries
command: node testing/dns_query_capture.mjs --chrome D:\a\_temp/chrome-for-testing/chrome-win64/chrome.exe https://example.com/ https://cloudflare.com/ https://crypto.cloudflare.com/
exit: 0
seconds: 62
```
accounts.google.com	1,65	udp
ad.doubleclick.net	1,65	udp
android.clients.google.com	1,65	udp
cdn.cookielaw.org	1,65	udp
clients2.google.com	1,65	udp
cloudflare.com	1,65	udp
content-autofill.googleapis.com	1,65	udp
crypto.cloudflare.com	1,65	udp
csp-reporting.cloudflare.com	1,65	udp
example.com	1,65	udp
googleads.g.doubleclick.net	1,65	udp
imagedelivery.net	1,65	udp
mtalk.google.com	1	udp
ot.www.cloudflare.com	1,65	udp
research.cloudflare.com	1,65	udp
static.cloudflareinsights.com	1,65	udp
update.googleapis.com	1,65	udp
www.cloudflare.com	1,65	udp
www.google.com	1,65	udp
www.googletagmanager.com	1,65	udp
system tasks	11
dns tasks	34
```

red steps: 0
