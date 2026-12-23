# native fixture documents
revision: 2ed3a7c46f1084e91a968c6e764933429046b19f
run: https://github.com/NDevTK/APIClient/actions/runs/51465686550 attempt 1

- plain FAIL: 1
- plain PASS: 12
- replay PASS: 3
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 14070f9d9fef39c68d01bf4d59753a8fed4f5fb4:
* plain:backface FAIL
* replay:backface UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | backface | FAIL | 59 | @H backface-p0=1 backface-p1=1 backface-p2=1 backface-p3=1 backface-p4=1 backface-p5=1 backface-p6=1 backface-p7=1 backface-p8=1 backface-p9=1 backface-p10=1 backface-p11=1 backface-p12=1 backface-p13=1 backface-p14=1 backface-p15=1 backface-p16=1 backface-p17=1 backface-p18=1 backface-p19=1 backface-p20=1 backface-p21=1 backface-p22=1 backface-p23=1 backface-p24=1 backface-p25=1 backface-p26=1 backface-p27=1 backface-p28=1 backface-p29=1 backface-p30=1 backface-p31=1 backface-p32=1 backface-p33=0 backface-p34=1 backface-p35=1 backface-p36=1 backface-p37=1 backface-p38=1 backface-p39=1 backfac |
| replay | backface | UNSCORED | 618 | UNSCORED, plain FAIL (FAIL: backface-p33 backface-p47 backface-v — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnosti) |

passes, with seconds:
plain:transform3d(10) plain:displaylockpaint(11) plain:displaylock(11) plain:framefocus(10) plain:scrollarea(13) plain:attrsink(16) replay:displaylockauto(157) plain:joincompose(20) plain:preserve3d(21) plain:isolation(23) plain:displaylockauto(26) plain:scrollicb(15) plain:csstransition(14) replay:displaylock(50) replay:attrsink(291) 
