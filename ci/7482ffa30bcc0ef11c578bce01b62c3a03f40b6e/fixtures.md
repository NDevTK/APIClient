# native fixture documents
revision: 7482ffa30bcc0ef11c578bce01b62c3a03f40b6e
run: https://github.com/NDevTK/APIClient/actions/runs/51453345306 attempt 1

- plain PASS: 13
- replay FAIL: 1
- replay NOT: 1
- replay PASS: 7
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* replay:ownrun FAIL
* replay:personslow NOT
* replay:replytwice UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | ownrun | FAIL | 118 | FAIL — ram OK; park OK; resume OK; same OK; slice FAIL (@WHY {"phase":"assert","cond":"f->pc.work_digest == f->resume_pc.work_digest","at":"engine/host/solver/flow.c:2934","reason":"a member the cold tier rebuilt (replayed) reached its parked stand series') |
| replay | personslow | NOT | 23 | NOT REPLAYED — ram OK; park OK; resume unscored (not asked: no pick reached the residue); same unscored (not asked: no pick reached the residue); slice unscored (not asked: no pick reached the residue) |
| replay | replytwice | UNSCORED | 524 | UNSCORED, plain unscored (timed out at 120 s) |

passes, with seconds:
plain:salerest(7) plain:overscroll(8) plain:declinekey(6) plain:actsheld(9) plain:errsale(17) plain:adoptrest(55) plain:replytwice(141) replay:pagerun(20) replay:overscroll(34) replay:msgorigin(174) replay:replypath(155) plain:replypath(22) plain:fetchreply(23) plain:pagerun(18) plain:ceupsale(51) plain:saleunfunded(56) plain:agentatomic(43) replay:declwake(48) replay:chainwrite(64) replay:secondpage(45) 
