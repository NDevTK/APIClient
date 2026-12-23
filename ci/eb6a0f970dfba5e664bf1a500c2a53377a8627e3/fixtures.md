# native fixture documents
revision: eb6a0f970dfba5e664bf1a500c2a53377a8627e3
run: https://github.com/NDevTK/APIClient/actions/runs/51386627404 attempt 1

- plain ABORT(134): 1
- plain FAIL: 1
- plain PASS: 16
- replay PASS: 1
- replay UNSCORED: 1
- NO ROW: 1

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* plain:containertransition ABORT(134)
* plain:scrollbarkept FAIL
* replay:containertransition UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | containertransition | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_style_declaration.c:1182","reason":"a page declares `scrollbar-gutter`, a property the followed Chrome ships and this engine has not built, so the declaration is dropped as an unknown one. Build the property (its grammar, computed value and every effect), or the supported property it aliases"} |
| plain | scrollbarkept | FAIL | 106 | @H scrollbarkept-w=0 scrollbarkept-e=0 scrollbarkept-x=0 scrollbarkept-s=0 scrollbarkept-f0=1 scrollbarkept-f1=1 scrollbarkept-f2=1 => FAIL |
| replay | containertransition | UNSCORED | 17 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_style_declaration.c:1182","reason":"a page declares `scrollbar-gutter`, a property the followed Chrome ships and this) |
| replay | scrollbarkept | NO ROW | | |

passes, with seconds:
plain:personscroll(6) plain:keptcontain(6) plain:scrollbars(6) plain:transitionevents(6) plain:srccontainer(7) plain:animclock(7) plain:transitionhidden(7) plain:sheettransition(4) replay:keptcontain(19) plain:contain(19) plain:gridcontain(20) plain:framescroll(22) plain:keptanim(16) plain:csstransition(20) plain:pseudoanim(18) plain:transitionstart(19) plain:getanims(17) 
