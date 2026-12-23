# native fixture documents
revision: c03a6f7f4963f97b5e6cef522896faa3c971e253
run: https://github.com/NDevTK/APIClient/actions/runs/51388954476 attempt 1

- plain FAIL: 1
- plain PASS: 18
- replay PASS: 2
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* plain:scrollbarkept FAIL
* replay:scrollbarkept UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | scrollbarkept | FAIL | 24 | @H scrollbarkept-w=0 scrollbarkept-e=0 scrollbarkept-x=0 scrollbarkept-s=0 scrollbarkept-f=1 => FAIL |
| replay | scrollbarkept | UNSCORED | 276 | UNSCORED, plain FAIL (FAIL: scrollbarkept-w scrollbarkept-e scrollbarkept-x scrollbarkept-s — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream ) |

passes, with seconds:
plain:keptcontain(6) plain:personscroll(7) plain:scrollbars(7) plain:containertransition(7) plain:animclock(7) plain:srccontainer(8) plain:transitionevents(8) plain:transitionhidden(8) plain:sheettransition(4) plain:gridrowmin(4) replay:keptcontain(16) replay:containertransition(18) plain:contain(6) plain:gridcontain(7) plain:framescroll(10) plain:keptanim(8) plain:csstransition(9) plain:pseudoanim(6) plain:getanims(7) plain:transitionstart(7) 
