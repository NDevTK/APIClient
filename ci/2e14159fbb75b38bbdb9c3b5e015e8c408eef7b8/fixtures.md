# native fixture documents
revision: 2e14159fbb75b38bbdb9c3b5e015e8c408eef7b8
run: https://github.com/NDevTK/APIClient/actions/runs/51446902675 attempt 1

- plain FAIL: 2
- plain PASS: 8
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* plain:displaylock FAIL
* plain:displaylockauto FAIL
* replay:displaylock UNSCORED
* replay:displaylockauto UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | displaylock | FAIL | 8 | @H displaylock-t0=1 displaylock-t1=1 displaylock-t2=1 displaylock-t3=1 displaylock-t4=1 displaylock-t5=1 displaylock-t6=1 displaylock-t7=1 displaylock-t8=1 displaylock-t9=0 displaylock-t10=0 displaylock-t11=1 displaylock-t12=1 displaylock-t13=1 displaylock-t14=1 displaylock-t15=1 displaylock-t16=1 displaylock-t17=1 displaylock-t18=1 displaylock-t19=1 displaylock-i0=1 displaylock-i1=1 displaylock-i2=1 displaylock-s0=1 displaylock-v0=1 displaylock-v1=1 displaylock-v2=1 displaylock-v3=1 displaylock-v4=1 displaylock-v5=1 displaylock-v6=1 displaylock-v7=1 displaylock-v8=1 displaylock-v9=1 displaylo |
| plain | displaylockauto | FAIL | 117 | @H displaylockauto-a=1 displaylockauto-b=1 displaylockauto-be=1 displaylockauto-c0=1 displaylockauto-c=1 displaylockauto-ce=0 displaylockauto-d=1 displaylockauto-de=1 displaylockauto-e0=1 displaylockauto-ee=1 displaylockauto-e=1 displaylockauto-ef=1 displaylockauto-g=1 displaylockauto-ge=1 displaylockauto-h=1 displaylockauto-he=1 displaylockauto-i=1 displaylockauto-ie=1 displaylockauto-j0=1 displaylockauto-j=1 displaylockauto-k=1 displaylockauto-k1=1 displaylockauto-k2=1 displaylockauto-m0=1 displaylockauto-m=1 displaylockauto-o=1 displaylockauto-p0=1 displaylockauto-p=1 => FAIL |
| replay | displaylock | UNSCORED | 45 | UNSCORED, plain FAIL (FAIL: displaylock-t9 displaylock-t10 displaylock-z0 — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its ) |
| replay | displaylockauto | UNSCORED | 405 | UNSCORED, plain FAIL (FAIL: displaylockauto-ce — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:displaylockpaint(6) plain:isolation(7) plain:scrollbars(7) plain:csstransition(6) plain:inputparts(19) plain:joincompose(21) plain:textcontents(22) plain:gridcontain(14) 
