# native fixture documents
revision: c644e671f7ca4f258c2e0746d7df5b1f3a8caa2d
run: https://github.com/NDevTK/APIClient/actions/runs/51363010011 attempt 1

- plain FAIL: 1
- plain PASS: 13
- replay PASS: 1
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* plain:sheettransition FAIL
* replay:sheettransition UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | sheettransition | FAIL | 5 | @H sheettransition-seq=0 sheettransition-n=1 sheettransition-o=1 sheettransition-w=1 => FAIL |
| replay | sheettransition | UNSCORED | 15 | UNSCORED, plain FAIL (FAIL: sheettransition-seq — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:linksheet(5) plain:transitionhidden(6) plain:csstransition(6) plain:linkrest(3) plain:webfont(6) plain:fragmenttarget(6) plain:transitionevents(6) plain:sheetblock(7) plain:loaddelay(7) plain:transitionstart(7) plain:sheetrest(5) plain:lazyimg(6) plain:fontload(6) replay:loaddelay(15) 
