# native fixture documents
revision: 25f6197c5dca6f00b55283220c2f6631b4f3be12
run: https://github.com/NDevTK/APIClient/actions/runs/51356771306 attempt 1

- plain PASS: 18
- replay FAIL: 1
- replay PASS: 3

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* replay:messaging FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | messaging | FAIL | 21 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2360","reason":"a candidate's delivery made the page ask `6:branch77:1:?3:===3); same FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2360","reason":"a candidate's delivery made the page ask `6:branch77:1:?3:===3); slice FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2360","rea |

passes, with seconds:
plain:triggered(18) plain:witnessclass(19) plain:storednamed(22) plain:msgchain(19) plain:stateattack(17) plain:recordrank(40) plain:messaging(22) plain:hashpark(11) plain:sparoute(12) replay:pieceslice(29) replay:triggered(44) plain:typedinput(5) plain:statesinks(5) plain:forms(6) plain:candarrive(5) plain:msghost(6) plain:msgorigin(9) plain:svgparseload(5) plain:pocaddr(5) plain:requestsink(54) replay:storednamed(21) 
