# native fixture documents
revision: d9a3ddd95c0667b5f9ad84095facfebfd2d24f30
run: https://github.com/NDevTK/APIClient/actions/runs/51138204280 attempt 1

- plain PASS: 16
- plain TIMEOUT: 3
- replay FAIL: 3
- replay PASS: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | clickhash | TIMEOUT | 420 | @H ch-click-driven=1 ch-click-sink=1 ch-click-poc=0 => INCOMPLETE |
| plain | messaging | TIMEOUT | 420 | @H sc-msg-ran=1 sc-msg-fork=1 xd-pin-a=1 xd-pin-b=1 xd-sender=0 xd-nosink=0 bc-msg-ran=1 bc-msg-fork=1 => INCOMPLETE |
| plain | storedreq | TIMEOUT | 420 | @H sq-ref-saved=1 sq-tok-saved=1 sq-track-reached=1 sq-track-marked=1 sq-track-open=1 sq-track-verified=1 sq-sync-reached=1 sq-sync-marked=1 sq-sync-open=1 sq-sync-verified=1 sq-note-reached=1 sq-note-marked=1 sq-note-verified=1 sq-never-reached=0 sq-never-plain=1 => INCOMPLETE |
| replay | enterkey | FAIL | 16 | FAIL — ram OK; park OK; resume FAIL (exit null); slice FAIL (exit null) |
| replay | personact | FAIL | 16 | FAIL — ram OK; park OK; resume FAIL (exit null); slice FAIL (exit null) |
| replay | personpointer | FAIL | 16 | FAIL — ram OK; park OK; resume FAIL (exit null); slice FAIL (exit null) |

passes, with seconds:
plain:personact(6) plain:focusring(7) plain:framefocusin(7) plain:enterkey(8) plain:personwheel(6) plain:refire(11) plain:forms(10) plain:webfont(39) plain:personrelay(5) plain:persontype(6) plain:framefocus(7) plain:personpointer(7) plain:validity(6) plain:typedinput(6) plain:refireact(9) plain:fontload(8) replay:webfont(158) 
