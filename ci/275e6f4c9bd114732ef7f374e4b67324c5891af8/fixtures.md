# native fixture documents
revision: 275e6f4c9bd114732ef7f374e4b67324c5891af8
run: https://github.com/NDevTK/APIClient/actions/runs/51334503166 attempt 1

- plain FAIL: 1
- plain PASS: 19
- replay PASS: 4

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:replysrc FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | replysrc | FAIL | 7 | @H rs-to-found=1 rs-to-fired=0 rs-fixed-no-fire=1 => FAIL |

passes, with seconds:
plain:pocgates(9) plain:firecond(9) plain:storedxss(13) plain:storedreq(9) plain:envmix(10) plain:recordrank(25) plain:refirereq(11) plain:refireact(13) plain:leanacts(20) plain:indexgate(8) replay:stateattack(28) replay:requestsink(456) plain:statesinks(6) plain:pathsrc(7) plain:stateattack(8) plain:pieceslice(6) plain:clickhash(6) plain:refire(9) plain:libstate(6) plain:refireopen(10) plain:requestsink(60) replay:recordrank(199) replay:storedxss(250) 
