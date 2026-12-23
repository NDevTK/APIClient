# native fixture documents
revision: 6c7d0a8e7892489723e5ef520dd4fe3ea0f658b7
run: https://github.com/NDevTK/APIClient/actions/runs/51244271670 attempt 1

- plain ABORT(134): 2
- plain FAIL: 1
- plain PASS: 13
- plain TIMEOUT: 4
- replay FAIL: 4

BROKEN HERE: passes, or is not there, at main 5c83384f136465f9003407635f8259db9e5185b9:
* plain:agentatomic ABORT(134)
* plain:ceupsale TIMEOUT
* plain:errsale TIMEOUT
* plain:gcsale TIMEOUT
* plain:salestep ABORT(134)
* plain:seedbase FAIL
* plain:srcstring TIMEOUT
* replay:drivenname FAIL
* replay:ioask FAIL
* replay:pacedclock FAIL
* replay:writeshapes FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | agentatomic | ABORT(134) | 60 | @WHY {"phase":"assert","cond":"g_nodes->ref_count == 0 && g_text->ref_count == 0","at":"engine/host/browser/core/dom/node_heap.c:168","reason":"the agent's DOM heap still holds 155079 node allocation(s) and 77539 text allocation(s) after the last document that could name them was destroyed. READ THE RATIO FIRST, because the two arenas count different things and the list of what each kind owns is node_heap.h's: an ATTRIBUTE with a value is three allocations, two here and one there, so nodes at TWICE text is an attribute list nothing freed; a TEXT, COMMENT or CDATASection is one of each, so node |
| plain | ceupsale | TIMEOUT | 420 | @H ce-upgrade-sale=0 => INCOMPLETE |
| plain | errsale | TIMEOUT | 420 | @H error-report-sale=0 => INCOMPLETE |
| plain | gcsale | TIMEOUT | 420 | @H sale-collection-costs-its-neighbourhood=0 => INCOMPLETE |
| plain | salestep | ABORT(134) | 12 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/static_guard.c:311","reason":"a flow wrote the browser module static quickjs.c:g_fg_frames+0 from fg_write+0x306 (pc 0x119ddf6; callers engine_reclaim_tail<engine_reclaim_edge<JS_ReclaimMemory<js_sell_in_step<js_call_c_function<JS_CallInternal<JS_CallInternal<async_func_resume<reaction_flow_step<js_reaction_park_resume<JS_ResumeParkedFlow<flow_resume_parked<flow_step<engine_sched_slice<engine_sched_step<run_scheduler<main<_start). A static is one value for every flow and realm: per-flow state belongs in a component record cap |
| plain | seedbase | FAIL | 4 | @H sb-found=1 sb-fired=0 sb-seed-reads-baseline=1 => FAIL |
| plain | srcstring | TIMEOUT | 420 | @H sr9-replace-fn=1 sr13-split=1 sr17-template=0 => INCOMPLETE |
| replay | drivenname | FAIL | 23 | FAIL — ram OK; park OK; resume OK; same FAIL (@WHY a COW key-order restore found the object's keys are not the set its layout entry saved: saved [], live [kind]. Every change to a shared object's key list is captured before it happens (add_proper); slice OK |
| replay | ioask | FAIL | 36 | FAIL — ram OK; park OK; resume FAIL (https://x.test/api/ioask-delay-skipped was asked for as forced unpinned undriven, milder than the uninterrupted run ever asked); same FAIL (https://x.test/api/ioask-threshold-crossed was asked for as forced unpinned undriven, milder than the uninterrupted run ever asked); slice OK |
| replay | pacedclock | FAIL | 24 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); park OK; resume FAIL (https://x.test/api/pc-at?at=3000 was asked for as derived unpinned undriven, milder than the uninterrupted run ever asked); same FAIL (https://x.test/api/pc-tick?at=1200 was asked for as forced unpinned undriven, milder than the uninterrupted run ever asked); slice FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_moves == f->resume_pc.stand_moves","at" |
| replay | writeshapes | FAIL | 20 | FAIL — ram OK; park OK; resume FAIL (https://x.test/api/writeshapes/write/held was asked for as derived unpinned driven, milder than the uninterrupted run ever asked); same FAIL (https://x.test/api/writeshapes/write/held was asked for as derived unpinned driven, milder than the uninterrupted run ever asked); slice OK |

passes, with seconds:
plain:pacedmessage(10) plain:checkact(12) plain:idbscopejson(50) plain:msgchain(9) plain:refireclickmsg(13) plain:pacedclock(4) plain:ioask(5) plain:clientextent(20) plain:driverow(4) plain:owedsale(115) plain:iothreshold(4) plain:idbkpinject(111) plain:importchain(387) 
