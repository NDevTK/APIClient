# native fixture documents
revision: 7692ad862e02f57f4430cd7ea91e2b09a3aa0f69
run: https://github.com/NDevTK/APIClient/actions/runs/51376581271 attempt 1

- plain FAIL: 1
- plain PASS: 18
- replay PASS: 2
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* plain:gridrowmin FAIL
* replay:gridrowmin UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | gridrowmin | FAIL | 20 | @H gridrowmin-r0=1 gridrowmin-r1=1 gridrowmin-r2=1 gridrowmin-r3=1 gridrowmin-r4=1 gridrowmin-r5=1 gridrowmin-r6=1 gridrowmin-r7=1 gridrowmin-r8=1 gridrowmin-r9=1 gridrowmin-r10=0 gridrowmin-r11=0 gridrowmin-r12=1 gridrowmin-r13=1 gridrowmin-r14=1 gridrowmin-r15=1 gridrowmin-r16=0 gridrowmin-r17=1 gridrowmin-r18=1 gridrowmin-r19=1 gridrowmin-r20=1 gridrowmin-r21=1 gridrowmin-r22=1 gridrowmin-r23=1 gridrowmin-r24=1 gridrowmin-r25=1 gridrowmin-r26=1 gridrowmin-r27=1 gridrowmin-r28=0 gridrowmin-r29=0 gridrowmin-r30=1 gridrowmin-r31=1 gridrowmin-r32=1 gridrowmin-r33=0 gridrowmin-r34=1 gridrowmin-r |
| replay | gridrowmin | UNSCORED | 38 | UNSCORED, plain FAIL (FAIL: gridrowmin-r10 gridrowmin-r11 gridrowmin-r16 gridrowmin-r28 gridrowmin-r29 gridrowmin-r33 — that is the whole of what this run left unanswered; each named row states its own claim where it is co) |

passes, with seconds:
plain:gridsizing(17) plain:gridtemplate(18) plain:gridnest4(20) plain:gridreplaced(16) plain:gridintrinsicw(16) plain:gridgap(16) plain:gridintrinsic(17) plain:gridtext(13) plain:sticky(14) replay:colwrap(37) plain:gridnest2(6) plain:gridnest8(6) plain:gridalign(6) plain:scrollbars(7) plain:gridauto(7) plain:gridminimum(7) plain:gridtight(7) plain:gridfill(6) plain:flexscroll(3) replay:scrollbars(19) 
