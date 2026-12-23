# native fixture documents
revision: 9c2c2e07ba11b499242f41036d9006cb6fdb5e8d
run: https://github.com/NDevTK/APIClient/actions/runs/51252139555 attempt 1

- plain PASS: 3
- replay FAIL: 1
- replay NOT: 1
- replay PASS: 12

BROKEN HERE: passes, or is not there, at main 6d4153c13068297a488788e9d582840e1710b844:
* replay:navxframe NOT
* replay:replywake FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | navxframe | NOT | 9 | NOT REPLAYED — ram OK; park OK; resume nothing parked; same nothing parked; slice nothing parked |
| replay | replywake | FAIL | 194 | FAIL — ram unscored (timed out at 120 s); park OK; resume OK; same OK; slice FAIL (@WHY {"phase":"assert","cond":"!waiting    landed    live    later < 0","at":"engine/host/solver/engine.c:13110","reason":"a replay waits at reply clock 20000168 for a reply its recorded path took at ) |

passes, with seconds:
plain:rafcancel(3) plain:framestarve(16) replay:framerace(17) replay:cownav(21) replay:arrivalexit(24) replay:parseblock(49) replay:rafcancel(21) replay:ownrun(75) replay:saledrive(132) plain:deferstarve(18) replay:framepair(19) replay:embeddedhints(20) replay:writeshapes(30) replay:framenav(179) replay:framestarve(238) 
