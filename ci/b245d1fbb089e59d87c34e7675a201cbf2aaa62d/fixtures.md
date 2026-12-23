# native fixture documents
revision: b245d1fbb089e59d87c34e7675a201cbf2aaa62d
run: https://github.com/NDevTK/APIClient/actions/runs/51231079931 attempt 1

- plain PASS: 13
- plain TIMEOUT: 1
- replay FAIL: 1
- replay PASS: 9

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | idb | TIMEOUT | 420 | @H idb-open=1 idb-record=1 idb-record-taint=1 loc-hash-param=1 idb-count-known=0 idb-count-unknown=0 idb-range-throw=0 idb-range-order=0 idb-index=1 idb-index-uniq=1 => INCOMPLETE |
| replay | routetimer | FAIL | 50 | FAIL — ram OK; park OK; resume FAIL (FAIL: resumed-doc (refused 0, armed 125, met 15, left 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream abo); slice FAIL (FAIL: resumed-doc (refused 0, armed 105, met 60, left 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream abo) |

passes, with seconds:
plain:driverow(17) plain:actstimer(78) plain:orphanlist(14) plain:messaging(15) plain:leanacts(105) plain:idbkpinject(151) plain:importchain(404) replay:driverow(151) replay:sale(163) replay:ownsplit(44) replay:actstimer(307) plain:drivenname(13) plain:routetimer(15) plain:freshrun(17) plain:recordrank(35) plain:requestsink(67) plain:rxhandler(221) replay:clickhash(45) replay:msgchain(51) replay:refireclickmsg(75) replay:orphanlist(150) replay:freshrun(158) 
