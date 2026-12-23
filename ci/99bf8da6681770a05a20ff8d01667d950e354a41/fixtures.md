# native fixture documents
revision: 99bf8da6681770a05a20ff8d01667d950e354a41
run: https://github.com/NDevTK/APIClient/actions/runs/51219737860 attempt 1

- plain ABORT(134): 1
- plain PASS: 11
- plain TIMEOUT: 8
- replay FAIL: 4

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | candbase | TIMEOUT | 420 | @H cbase-fired=0 => INCOMPLETE |
| plain | candstarve | TIMEOUT | 421 | @H fst-fired=0 => INCOMPLETE |
| plain | forkenum | TIMEOUT | 421 | @H forkenum-forin-array=0 forkenum-forin-string=0 forkenum-forof-array=0 => INCOMPLETE |
| plain | framemsg | TIMEOUT | 420 | @H fm-render=1 fm-sink=1 fm-poc=0 fm-poc-message=0 fm-coop-route=0 fm-attack-post=0 => INCOMPLETE |
| plain | idb | TIMEOUT | 421 | @H idb-open=1 idb-record=1 idb-record-taint=1 loc-hash-param=1 idb-count-known=0 idb-count-unknown=0 idb-range-throw=0 idb-range-order=0 idb-index=1 idb-index-uniq=1 => INCOMPLETE |
| plain | msgchaincoop | TIMEOUT | 421 | @H mcc-msg-sequence=1 mcc-msg-sink=1 mcc-no-opener-route=0 => INCOMPLETE |
| plain | navigation | TIMEOUT | 420 | @H sandbox-fetch=0 sandbox-fetch-detached=0 hostreq=1 hostreq-fork=1 nav-open=1 nav-door=0 flow-jar=0 realm-timeline=0 flow-jar-fork=0 time-origin-deferred=1 root-jar=1 blank-pin=1 proxy-sop=0 xdoc-read=0 xdoc-job=0 iframe-nav=0 realm-reclaim=0 route-seed=0 hist-state-symbols=0 nav-state-symbols=0 => INCOMPLETE |
| plain | replytwice | TIMEOUT | 420 | @H reply-twice=0 => INCOMPLETE |
| plain | routetimer | ABORT(134) | 15 | @WHY {"phase":"assert","cond":"f->pc.stand_moves == f->resume_pc.stand_moves","at":"engine/host/solver/flow.c:2722","reason":"a replayed member reached its parked coordinate (path work 369, parked 362) with 5 stand moves, where its parked path had made 6 — its replay made fewer moves below the coordinate than the parked path did"} |
| replay | driverow | FAIL | 13 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_moves == f->resume_pc.stand_moves","at":"engine/host/solver/flow.c:2722","reason":"a replayed member reached its parked coordinate (path work 18252, parked 1); slice FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_digest == f->resume_pc.stand_digest","at":"engine/host/solver/flow.c:2694","reason":"a member the cold tier rebuilt (replayed) reached its parked stand serie) |
| replay | refireclickmsg | FAIL | 34 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_moves == f->resume_pc.stand_moves","at":"engine/host/solver/flow.c:2722","reason":"a replayed member reached its parked coordinate (path work 1585, parked 15); park OK; resume OK; slice OK |
| replay | sale | FAIL | 124 | FAIL — ram OK; park OK; resume FAIL (FAIL: resumed-doc (refused 0, armed 5, met 4, left 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above ); slice FAIL (FAIL: resumed-doc (refused 0, armed 10, met 5, left 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above) |
| replay | xdmulti | FAIL | 12 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); park OK; resume FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); slice FAIL (@WHY {"phase":"assert","cond":"!engine_below_coordinate(parent)","at":"engine/host/solver/engine.c:7795","reason":"an arm was assembled a |

passes, with seconds:
plain:actstimer(45) plain:driverow(4) plain:freshrun(4) plain:idbkpinject(91) plain:importchain(382) plain:chainsale(415) plain:requestsink(87) plain:drivenname(13) plain:recordrank(30) plain:leanacts(81) plain:rxhandler(201) 
