# native fixture documents
revision: 463063944d1499baab658c78875ebf3ac5a0dcb5
run: https://github.com/NDevTK/APIClient/actions/runs/51315270360 attempt 1

- plain FAIL: 1
- plain PASS: 11
- replay PASS: 2
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:mathnumber FAIL
* replay:mathnumber UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | mathnumber | FAIL | 15 | @H mathnumber-l0=1 mathnumber-l1=1 mathnumber-l2=1 mathnumber-l3=1 mathnumber-l4=1 mathnumber-l5=1 mathnumber-l6=1 mathnumber-l7=1 mathnumber-l8=1 mathnumber-l9=1 mathnumber-l10=1 mathnumber-l11=1 mathnumber-l12=1 mathnumber-l13=1 mathnumber-l14=1 mathnumber-p0=1 mathnumber-p1=1 mathnumber-p2=1 mathnumber-p3=1 mathnumber-p4=1 mathnumber-p5=1 mathnumber-p6=1 mathnumber-p7=1 mathnumber-p8=1 mathnumber-p9=1 mathnumber-p10=0 mathnumber-p11=1 mathnumber-p12=1 mathnumber-p13=1 mathnumber-p14=0 mathnumber-p15=0 mathnumber-p16=1 mathnumber-p17=1 mathnumber-p18=1 mathnumber-p19=1 mathnumber-p20=1 mathn |
| replay | mathnumber | UNSCORED | 29 | UNSCORED, plain FAIL (FAIL: mathnumber-p10 mathnumber-p14 mathnumber-p15 mathnumber-p24 — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream abov) |

passes, with seconds:
plain:gridlisting(18) plain:gridintrinsic(19) plain:varspace(26) plain:tightvalues(12) plain:fontstyle(14) replay:varpaint(283) plain:varrollback(5) plain:gridminimum(5) plain:css(6) plain:varfont(6) plain:interpolation(6) plain:varpaint(28) replay:varrollback(13) 
