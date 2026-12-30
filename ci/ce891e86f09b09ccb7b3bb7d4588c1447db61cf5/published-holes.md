# Known holes at ce891e86f09b09ccb7b3bb7d4588c1447db61cf5

```
ok    locize 4.0.20: the proof fired
ok    locize 4.0.21: the proof did not fire: its record states no act of the person | Failed to load resource: the server responded with a status of 404 (Not Found)
ok    swagger-ui-2 2.2.0: the proof fired
ok    swagger-ui-2 2.2.10: the proof did not fire: its record states no act of the person
ok    hello 1.18.4: the proof fired
ok    hello 1.18.8: the proof did not fire: its record states no act of the person | Failed to load resource: the server responded with a status of 404 (Not Found)
ok    pym 1.3.1: the proof fired
ok    pym 1.3.2: the proof did not fire: its record states no act of the person | Failed to load resource: the server responded with a status of 404 (Not Found)
locize | 4.0.20 | query and message | found | at 12.0M units | 1 of 1 fire in Chrome
locize | 4.0.21 | query and message | nothing | after 100M units
swagger-ui-2 | 2.2.0 | query | NOT MEASURED | after 0M units | the solver ended: it crashed: panicked at renderer/js/src/spot.rs:160:25:
a text is wanted, and no unknown and nothing that is still to be converted
node:internal/url:818
      href = bindingUrl.parse(input, base, true);
                        ^

TypeError: Invalid URL
    at new URL (node:internal/url:818:25)
    at Server.<anonymous> (file:///home/runner/work/APIClient/APIClient/testing/findings/published.mjs:34:37)
    at Server.emit (node:events:519:28)
    at parserOnIncoming (node:_http_server:1186:12)
    at HTTPParser.parserOnHeadersComplete (node:_http_common:125:17) {
  code: 'ERR_INVALID_URL',
  input: '//',
  base: 'http://app.test'
}

Node.js v22.23.5
```
