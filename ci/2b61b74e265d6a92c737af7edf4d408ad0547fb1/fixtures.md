# native fixture documents
revision: 2b61b74e265d6a92c737af7edf4d408ad0547fb1
run: https://github.com/NDevTK/APIClient/actions/runs/51377246292 attempt 1

- plain PASS: 13
- replay FAIL: 1
- replay PASS: 1

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* replay:chainwrite FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | chainwrite | FAIL | 26 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"f != NULL && !f->cold && !f->ix_in && f->resume_armed && f->started == (f->dec_blob != NULL) && f != g_running","at":"engine/host/solver/flow.c:4688","reason":"a rebuild); park OK; resume OK; same OK; slice OK |

passes, with seconds:
plain:stateattack(6) plain:storearm(6) plain:storednamed(7) plain:chainwrite(8) plain:srcdoc(7) plain:messaging(7) plain:recordrank(15) plain:hashpark(4) plain:secondpage(5) plain:opencount(6) plain:refireopen(7) plain:framesink(4) plain:requestsink(52) replay:secondpage(18) 
