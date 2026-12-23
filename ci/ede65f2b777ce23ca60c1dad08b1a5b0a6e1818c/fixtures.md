# native fixture documents
revision: ede65f2b777ce23ca60c1dad08b1a5b0a6e1818c
run: https://github.com/NDevTK/APIClient/actions/runs/51247371878 attempt 1

- plain ABORT(134): 1
- plain FAIL: 1
- plain PASS: 12
- plain TIMEOUT: 1
- replay FAIL: 3
- replay PASS: 1

BROKEN HERE: passes, or is not there, at main 63d2429edaa4bb3c5cdcfe096efe2d7749ca76eb:
* plain:agentatomic ABORT(134)
* plain:seedbase FAIL
* plain:srcstring TIMEOUT
* replay:ioask FAIL
* replay:pacedclock FAIL
* replay:writeshapes FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | agentatomic | ABORT(134) | 50 | @WHY {"phase":"assert","cond":"g_nodes->ref_count == 0 && g_text->ref_count == 0","at":"engine/host/browser/core/dom/node_heap.c:168","reason":"the agent's DOM heap still holds 155079 node allocation(s) and 77539 text allocation(s) after the last document that could name them was destroyed. READ THE RATIO FIRST, because the two arenas count different things and the list of what each kind owns is node_heap.h's: an ATTRIBUTE with a value is three allocations, two here and one there, so nodes at TWICE text is an attribute list nothing freed; a TEXT, COMMENT or CDATASection is one of each, so node |
| plain | seedbase | FAIL | 14 | @H sb-found=1 sb-fired=0 sb-seed-reads-baseline=1 => FAIL |
| plain | srcstring | TIMEOUT | 420 | @H sr9-replace-fn=1 sr13-split=1 sr17-template=0 => INCOMPLETE |
| replay | ioask | FAIL | 22 | FAIL — ram OK; park OK; resume FAIL (https://x.test/api/ioask-delay-skipped was asked for as forced unpinned undriven, milder than the uninterrupted run ever asked); same FAIL (https://x.test/api/ioask-threshold-crossed was asked for as forced unpinned undriven, milder than the uninterrupted run ever asked); slice OK |
| replay | pacedclock | FAIL | 43 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); park OK; resume FAIL (https://x.test/api/pc-at?at=3000 was asked for as derived unpinned undriven, milder than the uninterrupted run ever asked); same FAIL (https://x.test/api/pc-tick?at=1200 was asked for as forced unpinned undriven, milder than the uninterrupted run ever asked); slice FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_moves == f->resume_pc.stand_moves","at" |
| replay | writeshapes | FAIL | 39 | FAIL — ram OK; park OK; resume FAIL (https://x.test/api/writeshapes/write/held was asked for as derived unpinned driven, milder than the uninterrupted run ever asked); same FAIL (https://x.test/api/writeshapes/write/held was asked for as derived unpinned driven, milder than the uninterrupted run ever asked); slice OK |

passes, with seconds:
plain:salestep(8) plain:gcsale(256) plain:clientextent(20) plain:pacedmessage(5) plain:checkact(5) plain:importchain(297) plain:ceupsale(379) replay:drivenname(13) plain:owedsale(60) plain:pacedclock(14) plain:idbscopejson(59) plain:ioask(14) plain:errsale(242) 
