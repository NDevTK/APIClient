# native fixture documents
revision: 05d99a99a69422a517e5c7f27e7170d3557c0aee
run: https://github.com/NDevTK/APIClient/actions/runs/51383856699 attempt 1

- plain FAIL: 1
- plain PASS: 13
- replay PASS: 2
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* plain:scrollbarkept FAIL
* replay:scrollbarkept UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | scrollbarkept | FAIL | 25 | @H scrollbarkept-w=0 scrollbarkept-e=0 scrollbarkept-x=0 scrollbarkept-s=0 scrollbarkept-f0=0 scrollbarkept-f1=0 scrollbarkept-f2=0 => FAIL |
| replay | scrollbarkept | UNSCORED | 225 | UNSCORED, plain FAIL (FAIL: scrollbarkept-w scrollbarkept-e scrollbarkept-x scrollbarkept-s scrollbarkept-f0 scrollbarkept-f1 scrollbarkept-f2 — that is the whole of what this run left unanswered; each named row states its) |

passes, with seconds:
plain:gridrowmin(6) plain:personscroll(6) plain:lazyimg(7) plain:clientextent(14) plain:scrollarea(9) plain:frameviewport(5) replay:colwrap(17) plain:scrollbars(4) plain:colwrap(4) plain:sticky(6) plain:framescroll(6) plain:scrollicb(4) plain:listbox(6) plain:ioclip(39) replay:scrollbars(17) 
