# native fixture documents
revision: dc91f2b4b466a34bd3c68e08fe9fff181f6efa79
run: https://github.com/NDevTK/APIClient/actions/runs/51274606801 attempt 1

- plain PASS: 18
- plain TIMEOUT: 2
- replay FAIL: 2

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* replay:deferstarve FAIL
* replay:messaging FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | candbase | TIMEOUT | 420 | @H cbase-fired=0 => INCOMPLETE |
| plain | chainsale | TIMEOUT | 420 | @H chain-sale-mark=0 => INCOMPLETE |
| replay | deferstarve | FAIL | 149 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"head >= 0 && f->born < FLOW_BORN_N && rework >= 0 && dec_n >= f->born_dec && reached->replies_taken >= f->born_replies","at":"engine/host/solver/engine.c:18684","reason"); park OK; resume OK; same OK; slice OK |
| replay | messaging | FAIL | 169 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_digest == f->resume_pc.stand_digest","at":"engine/host/solver/flow.c:2832","reason":"a member the cold tier rebuilt (replayed) reached its parked stand serie); same unscored (timed out at 120 s); slice OK |

passes, with seconds:
plain:driverow(14) plain:msghost(17) plain:actstimer(22) plain:pacedmessage(15) plain:deferstarve(54) plain:cutboot(27) plain:checkact(15) plain:routetimer(15) plain:mixinrest(62) plain:msgchain(16) plain:refireclickmsg(24) plain:cuthold(32) plain:messaging(17) plain:groupedreplaced(13) plain:idbscopejson(131) plain:splitunits(14) plain:idbkpinject(209) plain:gcsale(196) 
