# followed Chrome on Darwin
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: 08888c6d891010ff401eb5b86cc0bcbd26fca0d5
run: https://github.com/NDevTK/APIClient/actions/runs/50894650135 attempt 1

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
seconds: 8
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
seconds: 1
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
seconds: 61
```
713-xsc-918.mktoresp.com	1,65	udp
accounts.google.com	1,65	udp
ad.doubleclick.net	1,65	udp
alb.reddit.com	1,65	udp
analytics.twitter.com	1,65	udp
android.clients.google.com	1,65	udp
api.company-target.com	1,65	udp
assets.unicorn.studio	1,65	udp
cdn.cookielaw.org	1,65	udp
clients2.google.com	1,65	udp
cloudflare.com	1,65	udp
content-autofill.googleapis.com	1,65	udp
crypto.cloudflare.com	1,65	udp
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
