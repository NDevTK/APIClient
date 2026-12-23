# native fixture documents
revision: 420e1e16ffc5da70b12275845b96e01200faefc8
run: https://github.com/NDevTK/APIClient/actions/runs/51297369301 attempt 1

- plain PASS: 21
- plain TIMEOUT: 1
- replay FAIL: 1
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* plain:stateattack TIMEOUT
* replay:msgorigin FAIL
* replay:stateattack UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | stateattack | TIMEOUT | 420 | @H sa-match-stated=1 sa-slice-stated=1 sa-cookie-stated=1 sa-item-stated=1 sa-json-stated=0 => INCOMPLETE |
| replay | msgorigin | FAIL | 161 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:474","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); park OK; resume OK; same OK; slice unscored (timed out at 120 s) |
| replay | stateattack | UNSCORED | 316 | UNSCORED, plain unscored (timed out at 120 s) |

passes, with seconds:
plain:envbeside(6) plain:firecond(7) plain:msgchain(8) plain:pieceslice(6) plain:replysrc(6) plain:storedread(6) plain:witnessclass(4) plain:absentarm(6) plain:msghost(5) plain:statesinks(5) plain:attrsink(33) plain:pocgates(4) plain:indexgate(4) plain:framesink(5) plain:storedidb(6) plain:storedxss(7) plain:hashsinks(5) plain:msglist(6) plain:recordrank(17) plain:messaging(5) plain:msgorigin(6) 
