# native fixture documents
revision: fd0d1bacee864d42efb55f2828577d37ee7879b0
run: https://github.com/NDevTK/APIClient/actions/runs/51276899405 attempt 1

- plain PASS: 16
- plain TIMEOUT: 4
- replay NOT: 1
- replay PASS: 1

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* plain:msghost TIMEOUT
* plain:msglang TIMEOUT
* replay:msgorigin NOT

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | framemsg | TIMEOUT | 420 | @H fm-render=1 fm-sink=1 fm-poc=0 fm-poc-message=0 fm-coop-route=0 fm-attack-post=0 => INCOMPLETE |
| plain | msgchaincoop | TIMEOUT | 420 | @H mcc-msg-sequence=1 mcc-msg-sink=1 mcc-no-opener-route=0 => INCOMPLETE |
| plain | msghost | TIMEOUT | 420 | @H mh-at-refused=1 mh-hash-refused=1 mh-port-refused=1 mh-dots-refused=1 mh-ip-domain=1 mh-json-fired=0 => INCOMPLETE |
| plain | msglang | TIMEOUT | 420 | @H ml-sink=1 ml-poc=0 => INCOMPLETE |
| replay | msgorigin | NOT | 389 | NOT REPLAYED — ram OK; park OK; resume unscored (timed out at 120 s); same unscored (timed out at 120 s); slice unscored (timed out at 120 s) |

passes, with seconds:
plain:msgregexp(8) plain:msgprefix(8) plain:msgchain(9) plain:messaging(9) plain:srcmessage(10) plain:strdom(11) plain:rxtest(8) plain:hashpark(7) plain:scriptsrc(6) replay:msgregexp(38) plain:msgjson(11) plain:msgorigin(19) plain:regexfacet(9) plain:strdomrest(36) plain:hashsinks(16) plain:requestsink(71) plain:refireclickmsg(12) 
