# native fixture documents
revision: dbe42888f0e9a4ce4c04f7e7df7dda46bc4012bc
run: https://github.com/NDevTK/APIClient/actions/runs/51354709234 attempt 1

- plain PASS: 8
- replay FAIL: 1
- replay PASS: 10

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* replay:candslot FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | candslot | FAIL | 21 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2338","reason":"a candidate's delivery made the page ask `6:branch11:1:s6:csFl); same OK; slice OK |

passes, with seconds:
plain:declwake(8) plain:candslot(8) plain:refirexhr(10) plain:refireframe(12) replay:declwake(18) replay:refirexhr(60) replay:messaging(99) replay:refireframe(176) replay:cuthold(211) plain:linkrest(17) plain:refireclickmsg(23) plain:refiredrive(23) plain:msgorigin(24) replay:refiredrive(62) replay:refireclickmsg(92) replay:linkrest(60) replay:msgorigin(256) replay:idbkpinject(165) 
