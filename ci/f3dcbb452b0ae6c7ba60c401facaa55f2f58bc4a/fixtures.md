# native fixture documents
revision: f3dcbb452b0ae6c7ba60c401facaa55f2f58bc4a
run: https://github.com/NDevTK/APIClient/actions/runs/51229087014 attempt 1

- plain ABORT(134): 1
- plain FAIL: 4
- plain PASS: 7
- plain TIMEOUT: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | cutref | FAIL | 13 | @H cr-fired=0 cr-from-cut=0 => FAIL |
| plain | docreferrer | FAIL | 5 | @H document-referrer=0 => FAIL |
| plain | nrhop | ABORT(134) | 4 | @WHY {"phase":"assert","cond":"!err","at":"engine/host/solver/engine.c:2472","reason":"a send record's body is not RFC 4648 §4 base64 — xhr_request_op and the load job encode it"} |
| plain | pocaddr | FAIL | 5 | @H pa-ref-fired=0 pa-ref-attack=0 pa-name-fired=1 pa-name-attack=1 pa-hash-fired=1 pa-hash-attack=1 pa-hash-navigation=1 pa-query-fired=1 pa-query-attack=1 => FAIL |
| plain | recordrank | TIMEOUT | 420 | @H rr-post-facts=1 rr-third-facts=1 rr-me-assumes=1 rr-me-not-free=1 rr-acct-assumes=1 rr-plain-free=1 rr-name-only=1 rr-ref-only=0 rr-msg-opener=1 rr-both-address=1 rr-both-message=1 rr-me-finding-fired=1 rr-me-finding-assumes=1 => INCOMPLETE |
| plain | srcmessage | TIMEOUT | 420 | @H sr12-message=1 sr18-window-name=1 sr19-referrer=0 => INCOMPLETE |
| plain | wnameunk | FAIL | 4 | @H wname-unknown-no-example=0 => FAIL |

passes, with seconds:
plain:nrport(4) plain:ownsplit(7) plain:storedxss(11) plain:nrcsp(5) plain:nrfork(6) plain:linktwice(7) plain:framing(6) 
