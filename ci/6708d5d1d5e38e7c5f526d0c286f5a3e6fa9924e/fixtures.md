# native fixture documents
revision: 6708d5d1d5e38e7c5f526d0c286f5a3e6fa9924e
run: https://github.com/NDevTK/APIClient/actions/runs/51432661710 attempt 1

- plain FAIL: 1
- plain PASS: 7
- replay PASS: 1
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* plain:webkitscrollbar FAIL
* replay:webkitscrollbar UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | webkitscrollbar | FAIL | 8 | @H webkitscrollbar-r0=1 webkitscrollbar-r1=1 webkitscrollbar-r2=1 webkitscrollbar-r3=1 webkitscrollbar-r4=1 webkitscrollbar-r5=1 webkitscrollbar-r6=1 webkitscrollbar-r7=1 webkitscrollbar-r8=1 webkitscrollbar-r9=1 webkitscrollbar-r10=1 webkitscrollbar-r11=1 webkitscrollbar-r12=1 webkitscrollbar-r13=1 webkitscrollbar-r14=1 webkitscrollbar-r15=1 webkitscrollbar-r16=1 webkitscrollbar-r17=1 webkitscrollbar-r18=1 webkitscrollbar-r19=1 webkitscrollbar-r20=1 webkitscrollbar-r21=1 webkitscrollbar-r22=1 webkitscrollbar-r23=1 webkitscrollbar-r24=1 webkitscrollbar-r25=1 webkitscrollbar-r26=1 webkitscrollb |
| replay | webkitscrollbar | UNSCORED | 43 | UNSCORED, plain FAIL (FAIL: webkitscrollbar-button webkitscrollbar-thumb webkitscrollbar-corner — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H str) |

passes, with seconds:
plain:inputparts(6) plain:svguse(8) plain:scrollbars(8) plain:inlinesvg(8) plain:zoom(7) plain:svgimagepaint(8) plain:svgtext(11) replay:inlinesvg(20) 
