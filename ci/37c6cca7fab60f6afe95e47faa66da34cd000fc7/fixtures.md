# native fixture documents
revision: 37c6cca7fab60f6afe95e47faa66da34cd000fc7
run: https://github.com/NDevTK/APIClient/actions/runs/51223066568 attempt 1

- plain ABORT(134): 1
- plain PASS: 10
- plain TIMEOUT: 7
- replay FAIL: 5
- replay PASS: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | candstarve | TIMEOUT | 421 | @H fst-fired=0 => INCOMPLETE |
| plain | chainsale | TIMEOUT | 420 | @H chain-sale-mark=0 => INCOMPLETE |
| plain | forkenum | TIMEOUT | 420 | @H forkenum-forin-array=0 forkenum-forin-string=0 forkenum-forof-array=0 => INCOMPLETE |
| plain | framemsg | TIMEOUT | 420 | @H fm-render=1 fm-sink=1 fm-poc=0 fm-poc-message=0 fm-coop-route=0 fm-attack-post=0 => INCOMPLETE |
| plain | msgchaincoop | TIMEOUT | 420 | @H mcc-msg-sequence=1 mcc-msg-sink=1 mcc-no-opener-route=0 => INCOMPLETE |
| plain | navigation | TIMEOUT | 420 | @H sandbox-fetch=0 sandbox-fetch-detached=0 hostreq=1 hostreq-fork=1 nav-open=1 nav-door=0 flow-jar=0 realm-timeline=0 flow-jar-fork=0 time-origin-deferred=1 root-jar=1 blank-pin=1 proxy-sop=0 xdoc-read=0 xdoc-job=0 iframe-nav=0 realm-reclaim=0 route-seed=0 hist-state-symbols=0 nav-state-symbols=0 => INCOMPLETE |
| plain | replytwice | TIMEOUT | 420 | @H reply-twice=0 => INCOMPLETE |
| plain | routetimer | ABORT(134) | 4 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered otherwise than in the recording (engine_provide's residual names the inputs a path keeps no record of). Build: that input answered from the recipe at the replay's park"} |
| replay | actstimer | FAIL | 117 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); park OK; resume FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); slice OK |
| replay | clickhash | FAIL | 18 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); park OK; resume FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); slice FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path belo |
| replay | msgchain | FAIL | 18 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); park OK; resume FAIL (@WHY {"phase":"assert","cond":"!engine_below_coordinate(parent)","at":"engine/host/solver/engine.c:7795","reason":"an arm was assembled at engine.c:10322 off a replay at path work 330 below its parked); slice FAIL (@WHY {"phase":"assert","cond":"!engine_below_coordinate(parent)","at":"engine/host/solver/engine.c:7795","reason":"an arm was assembled at  |
| replay | refireclickmsg | FAIL | 19 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_moves == f->resume_pc.stand_moves","at":"engine/host/solver/flow.c:2725","reason":"a replayed member reached its parked coordinate (path work 232, parked 229); park OK; resume OK; slice OK |
| replay | sale | FAIL | 127 | FAIL — ram OK; park OK; resume FAIL (FAIL: resumed-doc (refused 0, armed 5, met 4, left 0, ended 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stre); slice OK |

passes, with seconds:
plain:actstimer(55) plain:requestsink(76) plain:rxhandler(209) plain:refireclickmsg(11) plain:leanacts(83) replay:driverow(100) plain:idbkpinject(87) plain:driverow(6) plain:msgchain(5) plain:recordrank(12) plain:importchain(218) 
