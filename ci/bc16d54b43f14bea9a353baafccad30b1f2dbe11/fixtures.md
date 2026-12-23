# native fixture documents
revision: bc16d54b43f14bea9a353baafccad30b1f2dbe11
run: https://github.com/NDevTK/APIClient/actions/runs/51257709974 attempt 1

- plain PASS: 2
- replay FAIL: 1
- replay NOT: 1
- replay PASS: 12
- replay UNSCORED: 3

BROKEN HERE: passes, or is not there, at main 8f9d6250c35e035a9164ce9728ad1a70a955a3e3:
* replay:framemsg UNSCORED
* replay:importchain UNSCORED
* replay:navxframe NOT
* replay:replytimer FAIL
* replay:routetimer UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | framemsg | UNSCORED | 682 | UNSCORED, plain unscored (timed out at 120 s) |
| replay | importchain | UNSCORED | 693 | UNSCORED, plain unscored (timed out at 120 s) |
| replay | navxframe | NOT | 14 | NOT REPLAYED — ram OK; park OK; resume nothing parked; same nothing parked; slice nothing parked |
| replay | replytimer | FAIL | 22 | FAIL — ram OK; park OK; resume FAIL (FAIL: resumed-doc (refused 0, armed 21, met 18, left 0, at rest 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H ); same OK; slice FAIL (FAIL: resumed-doc (refused 0, armed 12, met 10, left 0, at rest 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H ) |
| replay | routetimer | UNSCORED | 659 | UNSCORED, plain unscored (timed out at 120 s) |

passes, with seconds:
plain:framestarve(14) replay:timers(30) replay:parseblock(53) replay:arrivalexit(38) replay:resumeshapes(22) replay:deferframe(27) replay:replywake(217) plain:parseblock(5) replay:embeddedhints(23) replay:replyreferrer(22) replay:cownav(17) replay:requestunk(27) replay:scriptload(15) replay:pacedmessage(168) 
