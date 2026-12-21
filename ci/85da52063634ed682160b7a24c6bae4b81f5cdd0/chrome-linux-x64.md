# followed Chrome on Linux
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: 85da52063634ed682160b7a24c6bae4b81f5cdd0
run: https://github.com/NDevTK/APIClient/actions/runs/50904906987 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 1
```
OpenSSL 3.5.5 27 Jan 2026 (Library: OpenSSL 3.5.5 27 Jan 2026)
v22.24.0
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
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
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
seconds: 63
```
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
713-xsc-918.mktoresp.com	1,65	udp
accounts.google.com	1,65	udp
ad.doubleclick.net	1,65	udp
alb.reddit.com	1,65	udp
analytics.twitter.com	1,65	udp
android.clients.google.com	1,65	udp
api.company-target.com	1,65	udp
cdn.cookielaw.org	1,65	udp
clients2.google.com	1,65	udp
cloudflare.com	1,65	udp
content-autofill.googleapis.com	1,65	udp
crypto.cloudflare.com	1,65	udp
csp-reporting.cloudflare.com	1,65	udp
dsum-sec.casalemedia.com	1,65	udp
example.com	1,65	udp
googleads.g.doubleclick.net	1,65	udp
id.rlcdn.com	1,65	udp
image2.pubmatic.com	1,65	udp
imagedelivery.net	1,65	udp
insight.adsrvr.org	1,65	udp
js.adsrvr.org	1,65	udp
mtalk.google.com	1	udp
munchkin.marketo.net	1,65	udp
ot.www.cloudflare.com	1,65	udp
partners.tremorhub.com	1,65	udp
pixel.rubiconproject.com	1,65	udp
research.cloudflare.com	1,65	udp
s.company-target.com	1,65	udp
segments.company-target.com	1,65	udp
static.ads-twitter.com	1,65	udp
static.cloudflareinsights.com	1,65	udp
stats.g.doubleclick.net	1,65	udp
t.co	1,65	udp
tag-logger.demandbase.com	1,65	udp
tag.demandbase.com	1,65	udp
update.googleapis.com	1,65	udp
w3-reporting-nel.reddit.com	1,65	udp
www.cloudflare.com	1,65	udp
www.google.com	1,65	udp
www.googletagmanager.com	1,65	udp
system tasks	0
dns tasks	54
```

red steps: 0
