# native fixture documents
revision: 5224b0f109cc11b8f0f8bb412cc174c8c8e2c91b
run: https://github.com/NDevTK/APIClient/actions/runs/51101813754 attempt 1

- plain ABORT(134): 1
- plain PASS: 16

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | uasticky | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"to >= from","at":"engine/host/browser/core/timing/event_loop.c:1009","reason":"the event loop's clock jumped to 0.0012800000000000001 ms, before the reply clock's unit 346 it stands at — the monotonicity ask above decided otherwise"} |

passes, with seconds:
plain:texttransform(14) plain:selfnest(18) plain:weakhold(24) plain:rxmodstatic(287) plain:xdmulti(5) plain:slotunk(6) plain:timers(6) plain:rxmodule(138) plain:splitarr(5) plain:rxworker(227) plain:tablemembers(4) plain:uspunion(5) plain:scrollarea(14) plain:validity(3) plain:selectmembers(3) plain:tabytes(4) 
