# native fixture documents
revision: 3178941047599792e13ccf61c993773aecd37c77
run: https://github.com/NDevTK/APIClient/actions/runs/51387047418 attempt 1

- plain PASS: 10
- replay FAIL: 1
- replay PASS: 4

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* replay:requestunk FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | requestunk | FAIL | 146 | FAIL — ram OK; park OK; resume OK; same OK; slice FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_digest == f->resume_pc.stand_digest","at":"engine/host/solver/flow.c:2915","reason":"a member the cold tier rebuilt (replayed) reached its parked stand serie) |

passes, with seconds:
plain:stateattack(17) plain:storednamed(20) plain:requestunk(22) plain:chainwrite(22) plain:decoder(12) replay:chainwrite(67) replay:refireopen(158) plain:urlhref(7) plain:fileparse-text(7) plain:secondpage(7) plain:refireopen(9) plain:opencount(6) replay:secondpage(22) replay:refireact(27) 
