# native fixture documents
revision: 8b13f0baf2a02bce0dc697a76fe77d3d402a79d6
run: https://github.com/NDevTK/APIClient/actions/runs/51105341132 attempt 1

- plain FAIL: 1
- plain PASS: 66
- plain TIMEOUT: 5
- replay FAIL: 1
- replay PASS: 5
- replay UNSCORED: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | candstarve | TIMEOUT | 420 | @H fst-fired=0 => INCOMPLETE |
| plain | idb | TIMEOUT | 420 | @H idb-open=1 idb-record=1 idb-record-taint=1 loc-hash-param=1 idb-count-known=0 idb-count-unknown=0 idb-range-throw=0 idb-range-order=0 idb-index=1 idb-index-uniq=1 => INCOMPLETE |
| plain | messaging | TIMEOUT | 421 | @H sc-msg-ran=1 sc-msg-fork=1 xd-pin-a=1 xd-pin-b=1 xd-sender=0 xd-nosink=0 bc-msg-ran=1 bc-msg-fork=1 => INCOMPLETE |
| plain | pacedmessage | TIMEOUT | 420 | @H pm-near=0 pm-far=1 pm-worlds=1 => INCOMPLETE |
| plain | urlhref | FAIL | 6 | @H uh-built=1 uh-hash-fetched=1 uh-hash-no-request=1 uh-request-query=1 uh-eval-query=0 => FAIL |
| plain | uspiter | TIMEOUT | 421 | @H usp-url-unaddressed-record=0 usp-url-attacker-root=1 usp-url-append-unknown=0 usp-url-append-example=1 usp-body-append-unknown=1 usp-iter-key=1 usp-iter-counts=1 usp-foreach-value=1 usp-keys-fork=1 usp-mutate-read=1 usp-mutate-sink=1 usp-body-unknown=1 usp-empty-init=1 => INCOMPLETE |
| replay | linktwice | FAIL | 44 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"!e->deliv_seen    (has && e->deliv_runs > 0)","at":"engine/host/solver/solve.c:4910","reason":"an @S search reports a delivered byte observed while it holds no delivery ); slice OK |
| replay | pacedmessage | UNSCORED | 468 | UNSCORED, plain unscored (timed out at 120 s) |

passes, with seconds:
plain:rxsearch(7) plain:indexgate(7) plain:ownsplit(7) plain:inslotrec(4) plain:hashsinks(12) plain:prefixjoin(9) replay:statesinks(140) plain:strsearch(5) plain:linkfollow(5) plain:propkeyunk(8) plain:uriclass(8) plain:ownrun(17) plain:storedxss(36) plain:slicelen(9) plain:unkaddr(15) plain:determinism(7) plain:formsched(16) plain:orphan(43) plain:getiterfork(4) plain:envgate(4) plain:hashlink(5) plain:replypath(7) plain:refire(5) plain:linksheet(5) plain:iterclose(6) plain:splitarr(7) plain:seqenumrec(4) plain:locunk(12) plain:arrivalexit(5) plain:joincompose(6) plain:forms(8) plain:forinrec(5) plain:splitunits(10) plain:looplen(6) plain:eventwhich(6) plain:regexfacet(6) plain:urlparts(8) plain:xhrredirect(4) plain:sheetfork(5) plain:strdom(5) plain:perftl(14) replay:sheetfork(15) plain:shvalue(5) plain:sparoute(6) plain:slotunk(6) plain:candweak(4) replay:ownsplit(18) plain:sheetblock(7) plain:linktwice(8) plain:candcontra(4) plain:keydomain(16) replay:ownrun(64) plain:uspreckey(5) plain:keyfork(7) plain:timers(8) plain:statesinks(9) plain:toboolask(5) replay:looplen(13) plain:collkeys(5) plain:uspunion(6) plain:navigator(7) plain:declines(5) plain:symname(4) plain:pacedclock(5) plain:fetchreply(7) plain:worker(8) plain:tabytes(5) plain:hashpark(4) plain:cookieconst(4) plain:tasetunk(4) plain:msgorigin(12) 
