# Chrome 155.0.8059.84 on Linux
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: ec458df8ef8486fd6fedc2200e796ef278009c4f
run: https://github.com/NDevTK/APIClient/actions/runs/50920607290 attempt 1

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
seconds: 16
```
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
Chrome's first connection came 2408 ms after its launch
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
exit: 0
seconds: 63
```
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
https://example.com/: the first NetLog event came 629 ms after the launch
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
https://cloudflare.com/: the first NetLog event came 403 ms after the launch
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
https://crypto.cloudflare.com/: the first NetLog event came 403 ms after the launch
accounts.google.com	65,1	udp
ad.doubleclick.net	65,1	udp
android.clients.google.com	65,1	udp
cdn.cookielaw.org	65,1	udp
clients2.google.com	65,1	udp
cloudflare.com	65,1	udp
content-autofill.googleapis.com	65,1	udp
crypto.cloudflare.com	65,1	udp
example.com	65,1	udp
googleads.g.doubleclick.net	65,1	udp
imagedelivery.net	65,1	udp
mtalk.google.com	1	udp
ot.www.cloudflare.com	65,1	udp
research.cloudflare.com	65,1	udp
static.cloudflareinsights.com	65,1	udp
update.googleapis.com	65,1	udp
www.cloudflare.com	65,1	udp
www.google.com	65,1	udp
www.googletagmanager.com	65,1	udp
system tasks	0
dns tasks	33
ipv6 reachable	false
```

red steps: 0
