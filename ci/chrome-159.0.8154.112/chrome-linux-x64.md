# Chrome 159.0.8154.112 on Linux
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: ec458df8ef8486fd6fedc2200e796ef278009c4f
run: https://github.com/NDevTK/APIClient/actions/runs/50920616287 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 0
```
OpenSSL 3.5.5 27 Jan 2026 (Library: OpenSSL 3.5.5 27 Jan 2026)
v22.24.0
```

## chrome for testing 159.0.8154.112
command: bash -c testing/ci/chrome_for_testing.sh "$1.$2" "$2" > "$1.$2.path" && cat "$1.$2.path" - /home/runner/work/_temp/chrome-for-testing 159.0.8154.112
exit: 0
seconds: 5
```
/home/runner/work/_temp/chrome-for-testing.159.0.8154.112/chrome-linux64/chrome
```

## capture
command: node testing/wire_capture.mjs --chrome /home/runner/work/_temp/chrome-for-testing.159.0.8154.112/chrome-linux64/chrome /home/runner/work/_temp/capture/chrome-linux-x64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 0
seconds: 15
```
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
Chrome's first connection came 2204 ms after its launch
```

## platform row
command: node testing/followed_platform_row.mjs /home/runner/work/_temp/capture/chrome-linux-x64.jsonl 159.0.8154.112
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
    "linux-x86_64": {
      "userAgent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36",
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

## chrome for testing 155.0.8059.84
command: bash -c testing/ci/chrome_for_testing.sh "$1.$2" "$2" > "$1.$2.path" && cat "$1.$2.path" - /home/runner/work/_temp/chrome-for-testing 155.0.8059.84
exit: 0
seconds: 4
```
/home/runner/work/_temp/chrome-for-testing.155.0.8059.84/chrome-linux64/chrome
```

## page 155.0.8059.84
command: node testing/wire_capture.mjs --chrome /home/runner/work/_temp/chrome-for-testing.155.0.8059.84/chrome-linux64/chrome /home/runner/work/_temp/capture/chrome-linux-x64-page-155.0.8059.84.jsonl 48460
exit: 0
seconds: 9
```
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
Chrome's first connection came 625 ms after its launch
```

## page 159.0.8154.112
command: node testing/wire_capture.mjs --chrome /home/runner/work/_temp/chrome-for-testing.159.0.8154.112/chrome-linux64/chrome /home/runner/work/_temp/capture/chrome-linux-x64-page-159.0.8154.112.jsonl 48460
exit: 0
seconds: 9
```
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
Chrome's first connection came 405 ms after its launch
```

## wire changes, A 155.0.8059.84 and B 159.0.8154.112
command: node testing/wire_capture.mjs --compare /home/runner/work/_temp/capture/chrome-linux-x64-page-155.0.8059.84.jsonl /home/runner/work/_temp/capture/chrome-linux-x64-page-159.0.8154.112.jsonl
exit: 0
seconds: 0
```
transport: resumes: A false B true
transport: h2_preamble: A "[{\"type\":\"SETTINGS\",\"flags\":0,\"stream\":0,\"settings\":[[\"HEADER_TABLE_SIZE\",65536],[\"ENABLE_PUSH\",0],[\"INITIAL_WINDOW_SIZE\",6291456],[\"MAX_HEADER_LIST_SIZE\",262144]]},{\"type\":\"WINDOW_UPDATE\",\"flags\":0,\"stream\":0,\"increment\":15663105}]" B "[{\"type\":\"SETTINGS\",\"flags\":0,\"stream\":0,\"settings\":[[\"HEADER_TABLE_SIZE\",65536],[\"ENABLE_PUSH\",0],[\"INITIAL_WINDOW_SIZE\",6291456],[\"MAX_HEADER_LIST_SIZE\",262144]]},{\"type\":\"WINDOW_UPDATE\",\"flags\":0,\"stream\":0,\"increment\":15663105},{\"type\":\"SETTINGS\",\"flags\":1,\"stream\":0,\"settings\":[]}]"
request 0 field 4: A ["sec-ch-ua","\"Chromium\";v=\"155\", \"Not(A:Brand\";v=\"24\"","incremental/huffman"] B ["sec-ch-ua","\"Chromium\";v=\"159\", \"Not/A)Brand\";v=\"8\"","incremental/huffman"]
request 0 field 8: A ["user-agent","Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36","incremental/name-indexed/huffman"] B ["user-agent","Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36","incremental/name-indexed/huffman"]
request 1 field 5: A ["user-agent","Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36"] B ["user-agent","Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36"]
request 1 field 6: A ["sec-ch-ua","\"Chromium\";v=\"155\", \"Not(A:Brand\";v=\"24\""] B ["sec-ch-ua","\"Chromium\";v=\"159\", \"Not/A)Brand\";v=\"8\""]
connections: A 4 (3 without a request) B 4 (2 without a request); requests: A 2 B 2
6 differences: 0 caused by a managed Chrome policy, 6 not
```

## dns queries
command: node testing/dns_query_capture.mjs --chrome /home/runner/work/_temp/chrome-for-testing.159.0.8154.112/chrome-linux64/chrome https://example.com/ https://cloudflare.com/ https://crypto.cloudflare.com/
exit: 0
seconds: 63
```
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
https://example.com/: the first NetLog event came 558 ms after the launch
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
https://cloudflare.com/: the first NetLog event came 404 ms after the launch
[chrome_launch] Chrome's managed policies (/etc/opt/chrome_for_testing/policies/managed): none
https://crypto.cloudflare.com/: the first NetLog event came 406 ms after the launch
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
www.cloudflare.com	65,1	udp
www.google.com	65,1	udp
www.googletagmanager.com	65,1	udp
system tasks	0
dns tasks	43
ipv6 reachable	false
```

red steps: 0
