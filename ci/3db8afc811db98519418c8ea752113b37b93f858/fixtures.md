# native fixture documents
revision: 3db8afc811db98519418c8ea752113b37b93f858
run: https://github.com/NDevTK/APIClient/actions/runs/51373618800 attempt 1

- plain FAIL: 2
- plain PASS: 17
- replay PASS: 3
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* plain:gridrowmin FAIL
* plain:scrollbars FAIL
* replay:gridrowmin UNSCORED
* replay:scrollbars UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | gridrowmin | FAIL | 4 | @H gridrowmin-r0=1 gridrowmin-r1=1 gridrowmin-r2=1 gridrowmin-r3=1 gridrowmin-r4=1 gridrowmin-r5=1 gridrowmin-r6=1 gridrowmin-r7=1 gridrowmin-r8=1 gridrowmin-r9=1 gridrowmin-r10=0 gridrowmin-r11=0 gridrowmin-r12=1 gridrowmin-r13=1 gridrowmin-r14=1 gridrowmin-r15=0 gridrowmin-r16=0 gridrowmin-r17=1 gridrowmin-r18=1 gridrowmin-r19=1 gridrowmin-r20=1 gridrowmin-r21=1 gridrowmin-r22=1 gridrowmin-r23=0 gridrowmin-r24=1 gridrowmin-r25=1 gridrowmin-r26=1 gridrowmin-r27=1 gridrowmin-r28=0 gridrowmin-r29=0 gridrowmin-r30=0 gridrowmin-r31=0 gridrowmin-r32=0 gridrowmin-r33=0 => FAIL |
| plain | scrollbars | FAIL | 19 | @H scrollbars-r0=1 scrollbars-r1=1 scrollbars-r2=1 scrollbars-r3=1 scrollbars-r4=1 scrollbars-r5=1 scrollbars-r6=1 scrollbars-r7=1 scrollbars-r8=1 scrollbars-r9=1 scrollbars-r10=1 scrollbars-r11=1 scrollbars-r12=1 scrollbars-r13=1 scrollbars-r14=1 scrollbars-r15=1 scrollbars-r16=1 scrollbars-r17=1 scrollbars-r18=1 scrollbars-r19=1 scrollbars-r20=1 scrollbars-r21=1 scrollbars-r22=1 scrollbars-r23=1 scrollbars-r24=1 scrollbars-r25=1 scrollbars-r26=1 scrollbars-r27=1 scrollbars-r28=1 scrollbars-r29=1 scrollbars-r30=1 scrollbars-r31=1 scrollbars-r32=1 scrollbars-r33=1 scrollbars-r34=1 scrollbars-r |
| replay | gridrowmin | UNSCORED | 37 | UNSCORED, plain FAIL (FAIL: gridrowmin-r10 gridrowmin-r11 gridrowmin-r15 gridrowmin-r16 gridrowmin-r23 gridrowmin-r28 gridrowmin-r29 gridrowmin-r30 gridrowmin-r31 gridrowmin-r32 gridrowmin-r33 — that is the whole of what t) |
| replay | scrollbars | UNSCORED | 22 | UNSCORED, plain FAIL (FAIL: scrollbars-r61 — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:personscroll(4) plain:colwrap(4) plain:domscroll(4) plain:sticky(6) plain:listbox(6) plain:personpointer(5) plain:fitcontrol(5) plain:overflowclip(5) plain:scrollrest(26) replay:colwrap(21) replay:sticky(54) plain:sheettransition(16) plain:gridintrinsic(20) plain:framescroll(21) plain:flexscroll(17) plain:scrollrestore(16) plain:personwheel(17) plain:clientextent(25) plain:iothreshold(11) replay:domscroll(37) 
