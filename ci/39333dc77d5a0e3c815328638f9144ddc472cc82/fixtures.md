# native fixture documents
revision: 39333dc77d5a0e3c815328638f9144ddc472cc82
run: https://github.com/NDevTK/APIClient/actions/runs/51286269147 attempt 1

- plain PASS: 12
- replay FAIL: 1
- replay PASS: 5

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* replay:pacedmessage FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | pacedmessage | FAIL | 162 | FAIL — ram unscored (timed out at 120 s); park OK; resume FAIL (@WHY {"phase":"assert","cond":"!flow_in_prefix(f)","at":"engine/host/solver/engine.c:16081","reason":"a replay at path work 421 below its parked coordinate 437 rests with nothing to run but an arrival); same OK; slice OK |

passes, with seconds:
plain:msghost(5) plain:msglang(5) plain:hostappend(7) plain:agentcompile(8) plain:pacedmessage(5) plain:deferstarve(19) replay:routetimer(34) replay:linkfork(153) replay:messaging(154) plain:msglist(5) plain:msgregexp(6) plain:messaging(7) plain:routetimer(6) plain:cuthold(14) plain:idbscopejson(12) replay:worker(34) replay:deferstarve(234) 
