# native fixture documents
revision: 63408ebf7f1ea8f923814e0c988441a3016ab182
run: https://github.com/NDevTK/APIClient/actions/runs/51442240426 attempt 1

- plain PASS: 12
- replay FAIL: 1
- replay NOT: 1
- replay PASS: 10

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* replay:keptstep NOT
* replay:ownrun FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | keptstep | NOT | 33 | NOT REPLAYED — ram OK; park OK; resume unscored (not asked: no pick reached the residue); same unscored (not asked: no pick reached the residue); slice unscored (not asked: no pick reached the residue) |
| replay | ownrun | FAIL | 51 | FAIL — ram OK; park OK; resume OK; same OK; slice FAIL (@WHY {"phase":"assert","cond":"f->pc.work_digest == f->resume_pc.work_digest","at":"engine/host/solver/flow.c:2934","reason":"a member the cold tier rebuilt (replayed) reached its parked stand series') |

passes, with seconds:
plain:themeread(13) plain:firstvisit(14) plain:stateattack(14) plain:absentarm(10) plain:css(12) plain:ownrun(26) replay:firstvisit(35) replay:chainwrite(57) replay:ioask(61) replay:storednamed(49) replay:ownsplit(33) plain:pagerun(6) plain:ownsplit(6) plain:storednamed(7) plain:chainwrite(8) plain:fetchreply(7) plain:ioclip(40) replay:pagerun(20) replay:stateattack(25) replay:secondpage(28) replay:themeread(26) replay:observerrest(66) 
