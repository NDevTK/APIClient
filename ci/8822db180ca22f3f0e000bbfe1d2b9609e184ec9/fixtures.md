# native fixture documents
revision: 8822db180ca22f3f0e000bbfe1d2b9609e184ec9
run: https://github.com/NDevTK/APIClient/actions/runs/51300863985 attempt 1

- plain PASS: 22
- replay FAIL: 1
- replay PASS: 1

BROKEN HERE: passes, or is not there, at main d2c3e9176417b75a1d63ca6823cf61d72ca048b5:
* replay:stateattack FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | stateattack | FAIL | 16 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2309","reason":"a candidate's delivery made the page ask `6:branch81:1:b22:1:s); same FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2309","reason":"a candidate's delivery made the page ask `6:branch81:1:b22:1:s); slice FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2309","rea |

passes, with seconds:
plain:indexgate(5) plain:framesink(6) plain:stateattack(6) plain:pocgates(7) plain:storedread(6) plain:witnessclass(5) plain:absentarm(6) plain:recordrank(14) plain:msghost(6) plain:statesinks(5) plain:attrsink(29) plain:envbeside(6) plain:xhrsink(6) plain:firecond(6) plain:msgchain(7) plain:pieceslice(4) plain:storedidb(7) plain:storedxss(8) plain:hashsinks(7) plain:msglist(6) plain:messaging(5) plain:msgorigin(7) replay:msgorigin(256) 
