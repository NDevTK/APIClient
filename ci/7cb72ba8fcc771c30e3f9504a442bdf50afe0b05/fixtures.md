# native fixture documents
revision: 7cb72ba8fcc771c30e3f9504a442bdf50afe0b05
run: https://github.com/NDevTK/APIClient/actions/runs/51464780858 attempt 1

- plain FAIL: 1
- plain PASS: 15
- replay PASS: 1
- NO ROW: 3

BROKEN HERE: passes, or is not there, at main 14070f9d9fef39c68d01bf4d59753a8fed4f5fb4:
* plain:backface FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | backface | FAIL | 42 | @H backface-p0=1 backface-p1=1 backface-p2=1 backface-p3=1 backface-p4=1 backface-p5=1 backface-p6=1 backface-p7=1 backface-p8=1 backface-p9=1 backface-p10=1 backface-p11=1 backface-p12=1 backface-p13=1 backface-p14=1 backface-p15=1 backface-p16=1 backface-p17=1 backface-p18=1 backface-p19=1 backface-p20=1 backface-p21=1 backface-p22=1 backface-p23=1 backface-p24=1 backface-p25=1 backface-p26=1 backface-p27=1 backface-p28=1 backface-p29=1 backface-p30=1 backface-p31=1 backface-p32=1 backface-p33=0 backface-p34=1 backface-p35=1 backface-p36=1 backface-p37=1 backface-p38=1 backface-p39=1 backfac |
| replay | attrsink | NO ROW | | |
| replay | backface | NO ROW | | |
| replay | displaylockauto | NO ROW | | |

passes, with seconds:
plain:displaylockpaint(7) plain:transform3d(8) plain:displaylock(9) plain:scrollarea(8) plain:framefocus(7) plain:webfont(8) plain:attrsink(21) plain:joincompose(11) plain:preserve3d(12) plain:isolation(13) plain:displaylockauto(19) plain:scrollicb(13) plain:slotkeys(13) plain:csstransition(15) plain:fontload(9) replay:displaylock(32) 
