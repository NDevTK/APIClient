# Chrome 159.0.8154.112 on MINGW64_NT-10.0-26100
runner: Windows X64 (win25-vs2026 20261213.340.1)
revision: ec458df8ef8486fd6fedc2200e796ef278009c4f
run: https://github.com/NDevTK/APIClient/actions/runs/50920616287 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 0
```
OpenSSL 4.1.0 23 Oct 2026 (Library: OpenSSL 4.1.0 23 Oct 2026)
v22.24.0
```

## chrome for testing 159.0.8154.112
command: bash -c testing/ci/chrome_for_testing.sh "$1.$2" "$2" > "$1.$2.path" && cat "$1.$2.path" - D:\a\_temp/chrome-for-testing 159.0.8154.112
exit: 0
seconds: 2
```
D:\a\_temp/chrome-for-testing.159.0.8154.112/chrome-win64/chrome.exe
```

## capture
command: node testing/wire_capture.mjs --chrome D:\a\_temp/chrome-for-testing.159.0.8154.112/chrome-win64/chrome.exe D:\a\_temp/capture/chrome-windows-x64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 0
seconds: 15
```
Chrome's first connection came 2667 ms after its launch
```

## platform row
command: node testing/followed_platform_row.mjs D:\a\_temp/capture/chrome-windows-x64.jsonl 159.0.8154.112
exit: 0
seconds: 0
```
{
  "fullVersion": "159.0.8154.112",
  "brands": [
    {
      "brand": "Chromium",
      "version": "159",
      "fullVersion": "159.0.8154.112"
    },
    {
      "brand": "Not/A)Brand",
      "version": "8",
      "fullVersion": "8.0.0.0"
    }
  ],
  "platforms": {
    "windows-x86_64": {
      "userAgent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36",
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
}
vendor: "Google Inc."
```

## chrome for testing 155.0.8059.84
command: bash -c testing/ci/chrome_for_testing.sh "$1.$2" "$2" > "$1.$2.path" && cat "$1.$2.path" - D:\a\_temp/chrome-for-testing 155.0.8059.84
exit: 0
seconds: 3
```
D:\a\_temp/chrome-for-testing.155.0.8059.84/chrome-win64/chrome.exe
```

## page 155.0.8059.84
command: node testing/wire_capture.mjs --chrome D:\a\_temp/chrome-for-testing.155.0.8059.84/chrome-win64/chrome.exe D:\a\_temp/capture/chrome-windows-x64-page-155.0.8059.84.jsonl 48460
exit: 0
seconds: 10
```
Chrome's first connection came 1346 ms after its launch
```

## page 159.0.8154.112
command: node testing/wire_capture.mjs --chrome D:\a\_temp/chrome-for-testing.159.0.8154.112/chrome-win64/chrome.exe D:\a\_temp/capture/chrome-windows-x64-page-159.0.8154.112.jsonl 48460
exit: 0
seconds: 9
```
Chrome's first connection came 831 ms after its launch
```

## wire changes, A 155.0.8059.84 and B 159.0.8154.112
command: node testing/wire_capture.mjs --compare D:\a\_temp/capture/chrome-windows-x64-page-155.0.8059.84.jsonl D:\a\_temp/capture/chrome-windows-x64-page-159.0.8154.112.jsonl
exit: 0
seconds: 1
```
transport: resumes: A true B false
request 0 field 4: A ["sec-ch-ua","\"Chromium\";v=\"155\", \"Not(A:Brand\";v=\"24\"","incremental/huffman"] B ["sec-ch-ua","\"Chromium\";v=\"159\", \"Not/A)Brand\";v=\"8\"","incremental/huffman"]
request 0 field 8: A ["user-agent","Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36","incremental/name-indexed/huffman"] B ["user-agent","Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36","incremental/name-indexed/huffman"]
request 1 field 5: A ["user-agent","Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36","indexed"] B ["user-agent","Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36","indexed"]
request 1 field 6: A ["sec-ch-ua","\"Chromium\";v=\"155\", \"Not(A:Brand\";v=\"24\"","indexed"] B ["sec-ch-ua","\"Chromium\";v=\"159\", \"Not/A)Brand\";v=\"8\"","indexed"]
connections: A 3 (2 without a request) B 2 (1 without a request); requests: A 2 B 2
5 differences: 0 caused by a managed Chrome policy, 5 not
```

## dns queries
command: node testing/dns_query_capture.mjs --chrome D:\a\_temp/chrome-for-testing.159.0.8154.112/chrome-win64/chrome.exe https://example.com/ https://cloudflare.com/ https://crypto.cloudflare.com/
exit: 0
seconds: 62
```
https://example.com/: the first NetLog event came 419 ms after the launch
https://cloudflare.com/: the first NetLog event came 447 ms after the launch
https://crypto.cloudflare.com/: the first NetLog event came 899 ms after the launch
713-xsc-918.mktoresp.com	65,1	udp
accounts.google.com	65,1	udp
ad.doubleclick.net	65,1	udp
alb.reddit.com	65,1	udp
analytics.twitter.com	65,1	udp
api.company-target.com	65,1	udp
cdn.cookielaw.org	65,1	udp
clients2.google.com	65,1	udp
cloudflare.com	65,1	udp
content-autofill.googleapis.com	65,1	udp
crypto.cloudflare.com	65,1	udp
dsum-sec.casalemedia.com	65,1	udp
example.com	65,1	udp
googleads.g.doubleclick.net	65,1	udp
id.rlcdn.com	65,1	udp
image2.pubmatic.com	65,1	udp
imagedelivery.net	65,1	udp
insight.adsrvr.org	65,1	udp
js.adsrvr.org	65,1	udp
munchkin.marketo.net	65,1	udp
ot.www.cloudflare.com	65,1	udp
partners.tremorhub.com	65,1	udp
pixel.rubiconproject.com	65,1	udp
research.cloudflare.com	65,1	udp
s.company-target.com	65,1	udp
segments.company-target.com	65,1	udp
static.ads-twitter.com	65,1	udp
static.cloudflareinsights.com	65,1	udp
stats.g.doubleclick.net	65,1	udp
t.co	65,1	udp
tag-logger.demandbase.com	65,1	udp
tag.demandbase.com	65,1	udp
w3-reporting-nel.reddit.com	65,1	udp
www.cloudflare.com	65,1	udp
www.google.com	65,1	udp
www.googletagmanager.com	65,1	udp
system task	wpad:80	12
system tasks	12
dns tasks	44
ipv6 reachable	false
```

red steps: 0
