# native fixture documents
revision: 81ef628da5c42adc6ce246fdd1b5a2902624b440
run: https://github.com/NDevTK/APIClient/actions/runs/51260533806 attempt 1

- plain PASS: 4
- replay FAIL: 1
- replay PASS: 11

BROKEN HERE: passes, or is not there, at main 8f9d6250c35e035a9164ce9728ad1a70a955a3e3:
* replay:replywake FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | replywake | FAIL | 192 | FAIL — ram unscored (timed out at 120 s); park OK; resume FAIL (FAIL: resumed-doc (refused 0, armed 5, met 3, left 0, at rest 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H st); same OK; slice FAIL (FAIL: resumed-doc (refused 0, armed 2, met 1, left 0, at rest 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H st) |

passes, with seconds:
plain:cssfilter(10) plain:framestarve(37) replay:tablepaint(40) replay:drivenname(44) replay:parseblock(53) replay:cownav(42) replay:resumeshapes(41) replay:framestarve(337) plain:tablepaint(3) plain:deferstarve(20) replay:embeddedhints(25) replay:cssfilter(34) replay:rafcancel(20) replay:writeshapes(21) replay:scriptload(19) 
