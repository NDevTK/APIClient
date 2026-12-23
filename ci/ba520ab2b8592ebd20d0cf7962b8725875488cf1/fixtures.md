# native fixture documents
revision: ba520ab2b8592ebd20d0cf7962b8725875488cf1
run: https://github.com/NDevTK/APIClient/actions/runs/51358727122 attempt 1

- plain PASS: 14
- replay FAIL: 1
- replay PASS: 4

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* replay:candslot FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | candslot | FAIL | 17 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2352","reason":"a candidate's delivery made the page ask `6:branch11:1:s6:csFl); same OK; slice OK |

passes, with seconds:
plain:pieceslice(5) plain:candarrive(5) plain:messaging(7) plain:transformpaint(8) plain:scrollextent(9) plain:refirexhr(12) plain:importchain(320) replay:pieceslice(13) replay:stateattack(23) replay:messaging(89) plain:sticky(9) plain:storednamed(10) plain:msgorigin(10) plain:framescroll(9) plain:storedxss(8) plain:actstimer(23) plain:requestsink(41) replay:storednamed(24) 
