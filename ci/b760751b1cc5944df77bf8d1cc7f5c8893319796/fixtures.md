# native fixture documents
revision: b760751b1cc5944df77bf8d1cc7f5c8893319796
run: https://github.com/NDevTK/APIClient/actions/runs/51383532693 attempt 1

- plain PASS: 8
- replay FAIL: 1
- replay PASS: 9
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* replay:candstarve UNSCORED
* replay:pacedmessage FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | candstarve | UNSCORED | 586 | UNSCORED, plain unscored (timed out at 120 s) |
| replay | pacedmessage | FAIL | 43 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"pending_get_int(e, PEND_DUE) == reply_trail_due(reply_trail_row_of(f->trail, pending_get_int(e, PEND_SLOT)))","at":"engine/host/solver/engine.c:1052","reason":"a replay ); park OK; resume OK; same OK; slice FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_digest == f->resume_pc.stand_digest","at":"engine/host/solver/flow.c:2895","reason":"a member the cold tier rebuilt (replayed) reached its parked stand serie) |

passes, with seconds:
plain:candslot(4) plain:canvasimg(5) plain:requestunk(6) plain:refirexhr(10) replay:candarrive(18) replay:requestunk(36) replay:uspiter(18) replay:agentatomic(299) replay:messaging(332) plain:fileparse-text(17) plain:candarrive(19) plain:urlhref(19) plain:messaging(20) replay:candslot(49) replay:refirexhr(169) replay:msgorigin(392) replay:deferstarve(300) 
