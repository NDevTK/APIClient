# native fixture documents
revision: 6d44cda83b296560b8abcc18c251b019341f8cb4
run: https://github.com/NDevTK/APIClient/actions/runs/51268755525 attempt 1

- plain PASS: 10
- plain TIMEOUT: 2
- replay FAIL: 1
- replay PASS: 5

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* plain:agentcompile TIMEOUT
* plain:msglang TIMEOUT
* replay:messaging FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | agentcompile | TIMEOUT | 420 | @H agent-compile-replay=0 => INCOMPLETE |
| plain | msglang | TIMEOUT | 420 | @H ml-sink=1 ml-poc=0 => INCOMPLETE |
| replay | messaging | FAIL | 68 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_digest == f->resume_pc.stand_digest","at":"engine/host/solver/flow.c:2832","reason":"a member the cold tier rebuilt (replayed) reached its parked stand serie); same FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_digest == f->resume_pc.stand_digest","at":"engine/host/solver/flow.c:2832","reason":"a member the cold tier rebuilt (replayed) reached its parked stand serie); slice OK |

passes, with seconds:
plain:cspworker(5) plain:worker(5) plain:messaging(6) plain:routetimer(5) plain:agentatomic(14) replay:linkrest(20) replay:worker(26) replay:linkfork(93) plain:workererror(14) plain:rxworker(15) plain:pacedmessage(14) plain:linkunk(23) plain:linkfork(80) replay:workererror(35) replay:rxworker(145) 
