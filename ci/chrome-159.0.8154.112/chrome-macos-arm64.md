# Chrome 159.0.8154.112 on Darwin
runner: macOS ARM64 (macos26 20261215.0569.1)
revision: ec458df8ef8486fd6fedc2200e796ef278009c4f
run: https://github.com/NDevTK/APIClient/actions/runs/50920616287 attempt 1

## tools
command: bash -c openssl version && node --version
exit: 0
seconds: 0
```
OpenSSL 3.5.10 1 Dec 2026 (Library: OpenSSL 3.5.10 1 Dec 2026)
v22.24.0
```

## chrome for testing 159.0.8154.112
command: bash -c testing/ci/chrome_for_testing.sh "$1.$2" "$2" > "$1.$2.path" && cat "$1.$2.path" - /Users/runner/work/_temp/chrome-for-testing 159.0.8154.112
exit: 0
seconds: 8
```
/Users/runner/work/_temp/chrome-for-testing.159.0.8154.112/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing
```

## capture
command: node testing/wire_capture.mjs --chrome /Users/runner/work/_temp/chrome-for-testing.159.0.8154.112/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing /Users/runner/work/_temp/capture/chrome-macos-arm64.jsonl 48460 --site testing/fetch_metadata_site.mjs
exit: 0
seconds: 18
```
Chrome's first connection came 4358 ms after its launch
```

## platform row
command: node testing/followed_platform_row.mjs /Users/runner/work/_temp/capture/chrome-macos-arm64.jsonl 159.0.8154.112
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
    "macos-arm64": {
      "userAgent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36",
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
}
vendor: "Google Inc."
```

## chrome for testing 155.0.8059.84
command: bash -c testing/ci/chrome_for_testing.sh "$1.$2" "$2" > "$1.$2.path" && cat "$1.$2.path" - /Users/runner/work/_temp/chrome-for-testing 155.0.8059.84
exit: 0
seconds: 8
```
/Users/runner/work/_temp/chrome-for-testing.155.0.8059.84/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing
```

## page 155.0.8059.84
command: node testing/wire_capture.mjs --chrome /Users/runner/work/_temp/chrome-for-testing.155.0.8059.84/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing /Users/runner/work/_temp/capture/chrome-macos-arm64-page-155.0.8059.84.jsonl 48460
exit: 0
seconds: 12
```
Chrome's first connection came 3640 ms after its launch
```

## page 159.0.8154.112
command: node testing/wire_capture.mjs --chrome /Users/runner/work/_temp/chrome-for-testing.159.0.8154.112/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing /Users/runner/work/_temp/capture/chrome-macos-arm64-page-159.0.8154.112.jsonl 48460
exit: 0
seconds: 10
```
Chrome's first connection came 2018 ms after its launch
```

## wire changes, A 155.0.8059.84 and B 159.0.8154.112
command: node testing/wire_capture.mjs --compare /Users/runner/work/_temp/capture/chrome-macos-arm64-page-155.0.8059.84.jsonl /Users/runner/work/_temp/capture/chrome-macos-arm64-page-159.0.8154.112.jsonl
exit: 0
seconds: 1
```
request 0: only in B {"ordinal":0,"priority":{"exclusive":true,"dependency":0,"weight":256},"flags":37,"fields":[[":method","GET","indexed"],[":authority","wire.test:48460","incremental/name-indexed/huffman"],[":scheme","https","indexed"],[":path","/","indexed"],["sec-ch-ua","\"Chromium\";v=\"159\", \"Not/A)Brand\";v=\"8\"","incremental/huffman"],["sec-ch-ua-mobile","?0","incremental"],["sec-ch-ua-platform","\"macOS\"","incremental"],["upgrade-insecure-requests","1","incremental"],["user-agent","Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36","incremental/name-indexed/huffman"],["accept","text/html,application/xhtml+xml,application/xml;q=0.9,image/jxl,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7","incremental/name-indexed/huffman"],["sec-fetch-site","none","incremental/huffman"],["sec-fetch-mode","navigate","incremental/huffman"],["sec-fetch-user","?1","incremental"],["sec-fetch-dest","document","incremental/huffman"],["accept-encoding","gzip, deflate, br, zstd","incremental/name-indexed/huffman"],["accept-language","en-US,en;q=0.9","incremental/name-indexed/huffman"],["priority","u=0, i","incremental/huffman"]]}
request 1: only in B {"ordinal":1,"priority":{"exclusive":true,"dependency":0,"weight":220},"flags":37,"fields":[[":method","GET","indexed"],[":authority","wire.test:48460","indexed"],[":scheme","https","indexed"],[":path","/favicon.ico","without-indexing/name-indexed/huffman"],["sec-ch-ua-platform","\"macOS\"","indexed"],["user-agent","Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36","indexed"],["sec-ch-ua","\"Chromium\";v=\"159\", \"Not/A)Brand\";v=\"8\"","indexed"],["sec-ch-ua-mobile","?0","indexed"],["accept","image/jxl,image/avif,image/webp,image/apng,image/svg+xml,image/*,*/*;q=0.8","incremental/name-indexed/huffman"],["sec-fetch-site","same-origin","incremental/name-indexed/huffman"],["sec-fetch-mode","no-cors","incremental/name-indexed/huffman"],["sec-fetch-dest","image","incremental/name-indexed/huffman"],["referer","https://wire.test:48460/","incremental/name-indexed/huffman"],["accept-encoding","gzip, deflate, br, zstd","indexed"],["accept-language","en-US,en;q=0.9","indexed"],["priority","u=1, i","incremental/name-indexed/huffman"]]}
connections: A 2 (2 without a request) B 4 (3 without a request); requests: A 0 B 2
2 differences: 0 caused by a managed Chrome policy, 2 not
```

## dns queries
command: node testing/dns_query_capture.mjs --chrome /Users/runner/work/_temp/chrome-for-testing.159.0.8154.112/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing https://example.com/ https://cloudflare.com/ https://crypto.cloudflare.com/
exit: 1
seconds: 43
```
https://example.com/: the first NetLog event came 1013 ms after the launch
https://cloudflare.com/: the first NetLog event came 1211 ms after the launch
<anonymous_script>:1
]}
^

SyntaxError: Unexpected token ']', "]}" is not valid JSON
    at JSON.parse (<anonymous>)
    at capture (file:///Users/runner/work/APIClient/APIClient/testing/dns_query_capture.mjs:47:56)
    at async file:///Users/runner/work/APIClient/APIClient/testing/dns_query_capture.mjs:93:18

Node.js v22.24.0
```
reasons:
```
no line matched report.sh's reason patterns; the step's tail above is its only record
```

red steps: 1
