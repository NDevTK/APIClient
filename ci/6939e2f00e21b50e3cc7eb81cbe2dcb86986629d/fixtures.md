# native fixture documents
revision: 6939e2f00e21b50e3cc7eb81cbe2dcb86986629d
run: https://github.com/NDevTK/APIClient/actions/runs/51379673559 attempt 1

- plain ABORT(134): 1
- plain FAIL: 2
- plain PASS: 5
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* plain:scrollbarcolor FAIL
* plain:scrollbargutter FAIL
* plain:webkitscrollbar ABORT(134)
* replay:scrollbargutter UNSCORED
* replay:webkitscrollbar UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | scrollbarcolor | FAIL | 6 | @H scrollbarcolor-p0=1 scrollbarcolor-p1=1 scrollbarcolor-p2=1 scrollbarcolor-p3=1 scrollbarcolor-p4=1 scrollbarcolor-p5=1 scrollbarcolor-p6=1 scrollbarcolor-p7=1 scrollbarcolor-p8=1 scrollbarcolor-p9=0 scrollbarcolor-p10=1 scrollbarcolor-p11=1 scrollbarcolor-p12=1 scrollbarcolor-p13=1 scrollbarcolor-p14=1 scrollbarcolor-p15=1 scrollbarcolor-p16=1 scrollbarcolor-i=1 scrollbarcolor-r=1 scrollbarcolor-a=1 scrollbarcolor-b=1 scrollbarcolor-s=1 => FAIL |
| plain | scrollbargutter | FAIL | 7 | @H scrollbargutter-r0=1 scrollbargutter-r1=1 scrollbargutter-r2=1 scrollbargutter-r3=1 scrollbargutter-r4=1 scrollbargutter-r5=1 scrollbargutter-r6=1 scrollbargutter-r7=1 scrollbargutter-r8=1 scrollbargutter-r9=1 scrollbargutter-r10=1 scrollbargutter-r11=0 scrollbargutter-r12=1 scrollbargutter-r13=1 scrollbargutter-r14=1 scrollbargutter-r15=1 scrollbargutter-r16=1 scrollbargutter-r17=1 scrollbargutter-r18=1 scrollbargutter-r19=1 scrollbargutter-r20=1 scrollbargutter-r23=1 scrollbargutter-r24=1 scrollbargutter-r25=1 scrollbargutter-r26=0 scrollbargutter-r27=1 scrollbargutter-r28=1 scrollbargutt |
| plain | webkitscrollbar | ABORT(134) | 6 | @WHY {"phase":"assert","cond":"slot->match_made && (unsigned)id < 32u","at":"engine/host/browser/core/css/css_cascade_pass.c:544","reason":"an element's pseudo-element bits were read before its author match closed in this job; read its style first, which builds the match"} |
| replay | scrollbargutter | UNSCORED | 36 | UNSCORED, plain FAIL (FAIL: scrollbargutter-r11 scrollbargutter-r26 scrollbargutter-w12 — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream abov) |
| replay | webkitscrollbar | UNSCORED | 17 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"slot->match_made && (unsigned)id < 32u","at":"engine/host/browser/core/css/css_cascade_pass.c:544","reason":"an element's pseudo-element bits were read before its author) |

passes, with seconds:
plain:personscroll(6) plain:clientextent(10) plain:scrollbarwidth(6) plain:scrollbars(6) plain:framescroll(7) 
