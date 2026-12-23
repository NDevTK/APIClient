# native fixture documents
revision: bff322318c4325acb0548ccc4a26c24f7a736c14
run: https://github.com/NDevTK/APIClient/actions/runs/51338830478 attempt 1

- plain PASS: 19
- plain TIMEOUT: 1
- replay PASS: 3

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:refirexhr TIMEOUT

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | refirexhr | TIMEOUT | 420 | @H rx-fired=0 rx-recipe-reply=0 rx-refired=0 => INCOMPLETE |

passes, with seconds:
plain:pathsrc(4) plain:firecond(4) plain:storedxss(7) plain:replysrcbare(5) plain:requestroute(7) plain:scriptsrc(6) plain:xhrsink(5) plain:msglist(6) plain:requestsink(66) replay:replysrc(19) replay:stateattack(21) plain:replysrc(5) plain:pocgates(5) plain:stateattack(6) plain:requestunk(8) plain:requestdoors(9) plain:recordrank(14) plain:hostappend(8) plain:msgchain(6) plain:framesink(5) plain:attrsink(21) replay:storedxss(205) 
