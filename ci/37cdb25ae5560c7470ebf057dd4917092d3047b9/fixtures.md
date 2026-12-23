# native fixture documents
revision: 37cdb25ae5560c7470ebf057dd4917092d3047b9
run: https://github.com/NDevTK/APIClient/actions/runs/51214684162 attempt 1

- plain PASS: 16
- plain TIMEOUT: 5
- replay FAIL: 1
- replay PASS: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | actstimer | TIMEOUT | 420 | @H acts-timer-tick=1 acts-timer-scroll=1 acts-timer-close=0 acts-timer-open=1 acts-timer-click=1 acts-timer-message=1 => INCOMPLETE |
| plain | candbase | TIMEOUT | 420 | @H cbase-fired=0 => INCOMPLETE |
| plain | candstarve | TIMEOUT | 420 | @H fst-fired=0 => INCOMPLETE |
| plain | idb | TIMEOUT | 420 | @H idb-open=1 idb-record=1 idb-record-taint=1 loc-hash-param=1 idb-count-known=0 idb-count-unknown=0 idb-range-throw=0 idb-range-order=0 idb-index=1 idb-index-uniq=1 => INCOMPLETE |
| plain | requestsink | TIMEOUT | 421 | @H rq-to-found=1 rq-to-no-record=1 rq-to-fired=1 rq-go-fired-with-act=1 rq-to-left-stated=1 rq-go-left-stated=1 rq-to-assumes-none=1 rq-to-input=1 rq-go-record-same-origin=1 rq-id-marked=1 rq-other-marked=1 rq-pinned-marked=1 rq-click-marked=1 rq-forge-marked=1 rq-orphan-reached=1 rq-orphan-plain=1 rq-storage-reached=0 rq-storage-plain=1 => INCOMPLETE |
| replay | sale | FAIL | 91 | FAIL — ram OK; park OK; resume FAIL (FAIL: resumed-doc (refused 0, armed 4, met 3, left 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above ); slice OK |

passes, with seconds:
plain:strdom(6) plain:sale(10) plain:ownrun(12) plain:clickhash(6) plain:forkenumq(5) plain:idbkpinject(74) plain:freshrun(6) plain:slotkeys(5) replay:clickhash(14) plain:msgchain(26) plain:saleroot(28) plain:refireclickmsg(13) plain:ownsplit(7) plain:splitunits(7) plain:orphanlist(7) plain:recordrank(116) plain:leanacts(209) replay:msgchain(152) 
