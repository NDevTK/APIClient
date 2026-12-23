# native fixture documents
revision: 2ae6fc224c88199ac7e23fb45aeb35a321d3c6ff
run: https://github.com/NDevTK/APIClient/actions/runs/51330739770 attempt 1

- plain ABORT(134): 1
- plain FAIL: 1
- plain PASS: 18
- plain TIMEOUT: 1
- replay FAIL: 1
- replay PASS: 2

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:pieceslice FAIL
* plain:recordrank ABORT(134)
* replay:stateattack FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | framemsg | TIMEOUT | 420 | @H fm-render=1 fm-sink=1 fm-poc=0 fm-poc-message=0 fm-coop-route=0 fm-attack-post=0 => INCOMPLETE |
| plain | pieceslice | FAIL | 6 | @H ps-piece-poc=1 ps-cross-precondition=0 ps-split-poc=1 => FAIL |
| plain | recordrank | ABORT(134) | 6 | @WHY {"phase":"assert","cond":"rows[gi].ok    !rows[i].ok","at":"engine/host/test_forced.c:11993","reason":"the probe `rr-me-forced` reads 1 and the row it declares its 0 entailed by, `rr-me-assumes`, reads 0 — the declaration says this row cannot be answered while that one is not, and it was. The two are about different facts, so every reader this line tells to count them as ONE reading is being told something false. Read the expression that computes `rr-me-forced` against the one that computes `rr-me-assumes`; one of them names a quantity the other does not bound"} |
| replay | stateattack | FAIL | 20 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"(*names)[k - 1] == in","at":"engine/host/solver/flow.c:3526","reason":"priced slot 3 was named `localStorage[\"saItem\"]` at its first record and `localStorage[\"saJson\); same FAIL (@WHY {"phase":"assert","cond":"(*names)[k - 1] == in","at":"engine/host/solver/flow.c:3526","reason":"priced slot 3 was named `localStorage[\"saItem\"]` at its first record and `localStorage[\"saJson\); slice FAIL (@WHY {"phase":"assert","cond":"(*names)[k - 1] == in","at":"engine/host/solver/flow.c:3526","reason":"priced slot 3 was named `local |

passes, with seconds:
plain:pocgates(5) plain:firecond(6) plain:storedxss(8) plain:storedreq(6) plain:envmix(6) plain:clickhash(7) plain:typedinput(6) plain:framesink(6) plain:clobber(6) plain:witnessclass(5) replay:firecond(134) plain:pathsrc(6) plain:stateattack(6) plain:statesinks(7) plain:hashsinks(9) plain:windowname(6) plain:leanacts(17) plain:closureflag(6) plain:requestsink(65) replay:storedxss(231) 
