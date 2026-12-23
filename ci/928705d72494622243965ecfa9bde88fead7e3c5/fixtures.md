# native fixture documents
revision: 928705d72494622243965ecfa9bde88fead7e3c5
run: https://github.com/NDevTK/APIClient/actions/runs/51398988844 attempt 1

- plain PASS: 2
- replay FAIL: 1
- replay NOT: 1
- replay PASS: 20

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* replay:msgorigin NOT
* replay:pacedmessage FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | msgorigin | NOT | 405 | NOT REPLAYED — ram OK; park OK; resume unscored (timed out at 120 s); same unscored (timed out at 120 s); slice unscored (timed out at 120 s) |
| replay | pacedmessage | FAIL | 45 | FAIL — ram OK; park OK; resume OK; same OK; slice FAIL (@WHY {"phase":"assert","cond":"coord < 0    coord >= f->resume_pc.framed_work","at":"engine/host/solver/flow.c:2906","reason":"a rebuilt member's replayed path made a move at framed work 111, before t) |

passes, with seconds:
plain:pacedmessage(4) replay:candslot(20) replay:msgchain(32) replay:reopen(21) replay:declwake(17) replay:personrelay(28) replay:linkfork(97) replay:orphan(141) replay:msghost(205) replay:triggered(36) replay:agentatomic(484) plain:requestunk(4) replay:requestunk(55) replay:messaging(113) replay:refirexhr(59) replay:worker(24) replay:stateattack(24) replay:driverow(60) replay:storedread(17) replay:candarrive(21) replay:secondpage(21) replay:cuthold(295) 
