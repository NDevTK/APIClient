# native fixture documents
revision: 4e80c68f08d835565d5692e78ef398e9574c0acb
run: https://github.com/NDevTK/APIClient/actions/runs/51280161921 attempt 1

- plain PASS: 20
- plain TIMEOUT: 2
- replay FAIL: 1
- replay PASS: 1

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* replay:messaging FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | candbase | TIMEOUT | 421 | @H cbase-fired=0 => INCOMPLETE |
| plain | chainsale | TIMEOUT | 420 | @H chain-sale-mark=0 => INCOMPLETE |
| replay | messaging | FAIL | 169 | FAIL — ram OK; park OK; resume OK; same OK; slice FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_digest == f->resume_pc.stand_digest","at":"engine/host/solver/flow.c:2832","reason":"a member the cold tier rebuilt (replayed) reached its parked stand serie) |

passes, with seconds:
plain:msghost(13) plain:msglang(17) plain:agentcompile(22) plain:idbscopejson(26) plain:driverow(15) plain:refireclickmsg(23) plain:srcstring(15) plain:groupedreplaced(14) plain:deferstarve(46) plain:ceupsale(145) plain:idbkpinject(14) plain:msglist(16) plain:cuthold(31) plain:msgchain(16) plain:splitunits(14) plain:srcreach(15) plain:messaging(17) plain:pacedmessage(14) plain:errsale(112) plain:gcsale(150) replay:deferstarve(260) 
