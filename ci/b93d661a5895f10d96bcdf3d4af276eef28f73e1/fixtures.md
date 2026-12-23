# native fixture documents
revision: b93d661a5895f10d96bcdf3d4af276eef28f73e1
run: https://github.com/NDevTK/APIClient/actions/runs/51266344019 attempt 1

- plain PASS: 13
- replay FAIL: 1
- replay NOT: 1
- replay PASS: 6

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* replay:agentatomic NOT
* replay:pacedmessage FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | agentatomic | NOT | 536 | NOT REPLAYED — ram unscored (timed out at 120 s); park OK; resume unscored (timed out at 120 s); same unscored (timed out at 120 s); slice unscored (timed out at 120 s) |
| replay | pacedmessage | FAIL | 153 | FAIL — ram unscored (timed out at 120 s); park OK; resume FAIL (@WHY {"phase":"assert","cond":"!flow_in_prefix(f)","at":"engine/host/solver/engine.c:16050","reason":"a replay at path work 484 below its parked coordinate 500 rests with nothing to run but an arrival); same OK; slice FAIL (@WHY {"phase":"assert","cond":"now <= held","at":"engine/host/solver/flow.c:2691","reason":"a rebuilt member's mark was read at path work 411, past 387 where its parked path held it, and its replay ha) |

passes, with seconds:
plain:rxworker(5) plain:workererror(5) plain:pacedmessage(5) plain:linkrest(7) plain:hashlink(7) plain:salestep(10) plain:agentatomic(26) replay:worker(31) replay:linkrest(25) replay:linkfork(125) plain:cspworker(5) plain:worker(5) plain:messaging(6) plain:linkfollow(3) plain:linkunk(9) plain:linkfork(31) replay:workererror(22) replay:messaging(84) replay:rxworker(133) 
