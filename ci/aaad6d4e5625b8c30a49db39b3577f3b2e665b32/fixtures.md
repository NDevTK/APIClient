# native fixture documents
revision: aaad6d4e5625b8c30a49db39b3577f3b2e665b32
run: https://github.com/NDevTK/APIClient/actions/runs/51264225633 attempt 1

- plain PASS: 20
- replay FAIL: 1
- replay PASS: 3

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* replay:linkfork FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | linkfork | FAIL | 112 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); same FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); slice FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:472","reason":"a rebuilt member left its recorded  |

passes, with seconds:
plain:rxworker(5) plain:workererror(5) plain:srcmessage(6) plain:linkfollow(5) plain:linkimage(6) plain:linksheet(5) plain:linktwice(8) plain:agentatomic(36) plain:owedsale(22) plain:linkfork(43) replay:worker(27) plain:messaging(16) plain:cspworker(16) plain:pacedmessage(17) plain:worker(17) plain:linkrest(13) plain:linknest(13) plain:hashlink(13) plain:linkunk(21) plain:pacedclock(11) plain:parkmarks(12) replay:workererror(30) replay:messaging(121) 
