# native fixture documents
revision: f94506fb49d8fe0ef2547be132f73c8ee8109468
run: https://github.com/NDevTK/APIClient/actions/runs/51349173955 attempt 1

- plain PASS: 3
- replay FAIL: 1
- replay PASS: 3
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* replay:messaging FAIL
* replay:msgorigin UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | messaging | FAIL | 25 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"g_in_step == 0    f->pc.reask_slot == 0","at":"engine/host/solver/engine.c:7659","reason":"the clock of an arm owing its re-ask at path work 801 was read while its clone); same FAIL (@WHY {"phase":"assert","cond":"g_in_step == 0    f->pc.reask_slot == 0","at":"engine/host/solver/engine.c:7659","reason":"the clock of an arm owing its re-ask at path work 801 was read while its clone); slice FAIL (@WHY {"phase":"assert","cond":"g_in_step == 0    f->pc.reask_slot == 0","at":"engine/host/solver/engine.c:7659","reason":"the clock  |
| replay | msgorigin | UNSCORED | 24 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"g_in_step == 0    f->pc.reask_slot == 0","at":"engine/host/solver/engine.c:7659","reason":"the clock of an arm owing its re-ask at path work 633 was read while its clone) |

passes, with seconds:
plain:hashpark(3) plain:pocaddr(4) replay:stateattack(26) plain:svgparseload(11) replay:msgchain(47) replay:msghost(322) 
