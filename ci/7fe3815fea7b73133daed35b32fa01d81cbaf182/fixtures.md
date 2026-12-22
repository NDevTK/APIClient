# native fixture documents
revision: 7fe3815fea7b73133daed35b32fa01d81cbaf182
run: https://github.com/NDevTK/APIClient/actions/runs/51165366201 attempt 1

- plain FAIL: 2
- plain PASS: 12
- plain TIMEOUT: 4
- replay UNSCORED: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | clickhash | TIMEOUT | 420 | @H ch-click-driven=1 ch-click-sink=1 ch-click-poc=0 => INCOMPLETE |
| plain | forkenum | TIMEOUT | 420 | @H forkenum-forin-array=0 forkenum-forin-string=0 forkenum-forof-array=0 => INCOMPLETE |
| plain | onepresence | FAIL | 14 | @H onepresence-property-first=0 onepresence-identifier-first=1 => FAIL |
| plain | ownsplit | TIMEOUT | 420 | @H ownsplit-end=1 ownsplit-one=0 ownsplit-throws=1 => INCOMPLETE |
| plain | recordrank | TIMEOUT | 420 | @H rr-post-facts=1 rr-third-facts=1 rr-me-assumes=1 rr-me-not-free=1 rr-acct-assumes=0 rr-plain-free=1 rr-name-only=1 rr-ref-only=1 rr-msg-opener=1 rr-both-address=1 rr-both-message=1 rr-me-finding-fired=1 rr-me-finding-assumes=1 => INCOMPLETE |
| plain | salekeep | FAIL | 23 | @H sale-keep-same-record=0 => FAIL |
| replay | onepresence | UNSCORED | 28 | UNSCORED, plain FAIL (FAIL: onepresence-property-first — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |
| replay | ownsplit | UNSCORED | 570 | UNSCORED, plain unscored (timed out at 120 s) |

passes, with seconds:
plain:forkenumq(17) plain:salefloor(19) plain:envarm(14) plain:refireclickmsg(21) plain:linktwice(18) plain:idbkpinject(262) plain:splitunits(18) plain:sale(19) plain:absentarm(139) plain:candbase(190) plain:hostarm(58) plain:ownrun(44) 
