# native fixture documents
revision: ae3daad595621e0e6983035c2a45f4e48d3eb8cc
run: https://github.com/NDevTK/APIClient/actions/runs/51304299162 attempt 1

- plain PASS: 22
- replay FAIL: 1
- replay PASS: 1

BROKEN HERE: passes, or is not there, at main d2c3e9176417b75a1d63ca6823cf61d72ca048b5:
* replay:stateattack FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | stateattack | FAIL | 35 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2309","reason":"a candidate's delivery made the page ask `6:branch81:1:b22:1:s); same FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2309","reason":"a candidate's delivery made the page ask `6:branch81:1:b22:1:s); slice FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2309","rea |

passes, with seconds:
plain:storedread(14) plain:stateattack(16) plain:indexgate(16) plain:absentarm(17) plain:msghost(15) plain:xhrsink(14) plain:msgchain(15) plain:storedidb(16) plain:hashsinks(16) plain:messaging(16) plain:attrsink(49) plain:pocgates(5) plain:witnessclass(6) plain:framesink(6) plain:envbeside(4) plain:statesinks(5) plain:firecond(5) plain:pieceslice(6) plain:recordrank(17) plain:msglist(7) plain:storedxss(8) plain:msgorigin(5) replay:msgorigin(140) 
