# native fixture documents
revision: 226507a40c66afca023ad462894c154e01d277be
run: https://github.com/NDevTK/APIClient/actions/runs/51124292600 attempt 1

- plain PASS: 11
- plain TIMEOUT: 1
- replay FAIL: 1
- replay PASS: 3

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | idb | TIMEOUT | 420 | @H idb-open=1 idb-record=1 idb-record-taint=1 loc-hash-param=1 idb-count-known=0 idb-count-unknown=0 idb-range-throw=0 idb-range-order=0 idb-index=1 idb-index-uniq=1 => INCOMPLETE |
| replay | pacedmessage | FAIL | 88 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"pending_get_int(e, PEND_DUE) == reply_trail_due(reply_trail_row_of(f->trail, pending_get_int(e, PEND_SLOT)))","at":"engine/host/solver/engine.c:991","reason":"a replay r); park OK; resume OK; slice OK |

passes, with seconds:
plain:ownsplit(5) plain:pacedmessage(5) plain:statesinks(8) plain:sheetfork(5) plain:uspreckey(5) plain:ownrun(12) replay:ownsplit(30) replay:linktwice(34) plain:looplen(5) plain:sparoute(5) plain:linktwice(7) plain:absentarm(8) plain:recordrank(67) replay:looplen(15) 
