# native fixture documents
revision: 879d467b8bb6118c6a5aa343a51f9f8462fe7b4a
run: https://github.com/NDevTK/APIClient/actions/runs/51321471646 attempt 1

- plain FAIL: 1
- plain PASS: 18
- replay PASS: 2
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:inlineshift FAIL
* replay:inlineshift UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | inlineshift | FAIL | 8 | @H inlineshift-r0=1 inlineshift-r1=1 inlineshift-r2=1 inlineshift-r3=0 inlineshift-r4=1 inlineshift-r5=1 inlineshift-r6=1 inlineshift-p2=1 inlineshift-p3=1 inlineshift-p4=1 inlineshift-p5=1 inlineshift-p6=1 => FAIL |
| replay | inlineshift | UNSCORED | 20 | UNSCORED, plain FAIL (FAIL: inlineshift-r3 — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:mathnumber(6) plain:flexcolumn(6) plain:gridintrinsic(7) plain:flexautomargin(5) plain:flexcolwrap(7) plain:colwrap(7) plain:flexratio(6) plain:scrollflex(3) plain:shadowstyle(4) replay:inlinecontext(22) plain:varrollback(6) plain:flexshorthand(6) plain:inlinecontext(9) plain:flexgap(6) plain:flexpctratio(6) plain:flexnone(6) plain:flexcolcb(5) plain:personwheel(6) plain:varpaint(32) replay:flexcolumn(20) 
