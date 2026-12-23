# native fixture documents
revision: 7a93e828cafbcdf37599a384963e2839681fd4f0
run: https://github.com/NDevTK/APIClient/actions/runs/51379067723 attempt 1

- plain ABORT(134): 1
- plain PASS: 7
- replay FAIL: 1
- replay PASS: 6
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* replay:fileparse-worker UNSCORED
* replay:requestunk FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | fileparse-worker | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"!flow_running()    (!flow_running()->delivery_contradicted && !flow_running()->cand_measured)","at":"engine/host/solver/decide.c:2292","reason":"a candidate whose delivery contradicted its recorded path, or that emitted its measurement, asked another decision before it parked — the contradiction raises the yield request and the preempt policy parks it at the next dispatch, so a second ask means C code ran on between the two"} |
| replay | fileparse-worker | UNSCORED | 15 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"!flow_running()    (!flow_running()->delivery_contradicted && !flow_running()->cand_measured)","at":"engine/host/solver/decide.c:2292","reason":"a candidate whose delive) |
| replay | requestunk | FAIL | 39 | FAIL — ram OK; park OK; resume OK; same OK; slice FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_digest == f->resume_pc.stand_digest","at":"engine/host/solver/flow.c:2895","reason":"a member the cold tier rebuilt (replayed) reached its parked stand serie) |

passes, with seconds:
plain:urlhref(6) plain:decoder(6) plain:fileparse-text(6) replay:urlhref(20) replay:decoder(24) replay:fileparse-text(41) plain:clockbytes(6) plain:triggered(6) plain:canvasimg(7) plain:requestunk(7) replay:clockbytes(22) replay:canvasimg(35) replay:triggered(42) 
