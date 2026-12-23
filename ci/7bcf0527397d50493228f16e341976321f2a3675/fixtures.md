# native fixture documents
revision: 7bcf0527397d50493228f16e341976321f2a3675
run: https://github.com/NDevTK/APIClient/actions/runs/51316632598 attempt 1

- plain PASS: 22
- replay FAIL: 1
- replay PASS: 1

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* replay:msgorigin FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | msgorigin | FAIL | 162 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/decide.c:474","reason":"a rebuilt member left its recorded path below its parked coordinate — an input of its path was answered oth); park OK; resume OK; same OK; slice OK |

passes, with seconds:
plain:absentarm(16) plain:indexgate(18) plain:storedread(18) plain:stateattack(19) plain:msghost(16) plain:xhrsink(15) plain:msgchain(17) plain:storedidb(17) plain:hashsinks(17) plain:messaging(16) plain:attrsink(49) replay:stateattack(37) plain:pocgates(8) plain:witnessclass(11) plain:framesink(12) plain:statesinks(9) plain:envbeside(8) plain:firecond(9) plain:pieceslice(9) plain:recordrank(26) plain:msglist(7) plain:storedxss(11) plain:msgorigin(7) 
