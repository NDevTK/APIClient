# native fixture documents
revision: 0e8d84a9d8b05f83d7246e6e85c40971f5f51362
run: https://github.com/NDevTK/APIClient/actions/runs/51292501080 attempt 1

- plain ABORT(134): 1
- plain FAIL: 1
- plain PASS: 14
- replay FAIL: 1
- replay PASS: 6

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* plain:gridtight FAIL
* plain:transitionhidden ABORT(134)
* replay:commitstyles FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | gridtight | FAIL | 5 | @H gridtight-0=0 gridtight-1=0 gridtight-2=0 gridtight-3=0 gridtight-4=1 gridtight-5=0 gridtight-6=0 gridtight-t0=0 gridtight-t1=0 => FAIL |
| plain | transitionhidden | ABORT(134) | 6 | @WHY {"phase":"assert","cond":"JS_IsArray(path)","at":"engine/host/browser/core/events/event.c:259","reason":"§2.9's first event path item was asked for outside a dispatch — the event has no path, so §4.8's composed-flag condition has no subject to be about"} |
| replay | commitstyles | FAIL | 28 | FAIL — ram OK; park OK; resume OK; same FAIL (@WHY {"phase":"assert","cond":"g_dom_site_n <= g_dom_site_folds","at":"engine/host/solver/dom_cow.c:1013","reason":"the DOM census counted more session-distinct sites than per-flow first-executions — ); slice OK |

passes, with seconds:
plain:keyframes(5) plain:interpolation(6) plain:keyframeeffect(5) plain:animclock(5) plain:resolvedmargin(6) plain:getanims(7) plain:shadowhide(7) replay:interpolation(21) replay:transitionevents(39) replay:pseudoanim(120) plain:shapevalue(5) plain:pseudoanim(5) plain:commitstyles(6) plain:transitionevents(5) plain:csstransition(5) plain:shadowstyle(5) plain:clippath(5) replay:keyframeeffect(15) replay:getanims(19) replay:animclock(23) 
