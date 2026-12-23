# native fixture documents
revision: ee143ef35f227c238517aed38353508f1030b940
run: https://github.com/NDevTK/APIClient/actions/runs/51430456469 attempt 1

- plain FAIL: 2
- plain PASS: 16
- replay PASS: 2
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* plain:inlinesvg FAIL
* plain:webkitscrollbar FAIL
* replay:inlinesvg UNSCORED
* replay:webkitscrollbar UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | inlinesvg | FAIL | 10 | @H inlinesvg-once=0 inlinesvg-block=1 inlinesvg-flex=1 inlinesvg-line=1 inlinesvg-round=1 inlinesvg-visible=1 inlinesvg-border=1 inlinesvg-over=1 inlinesvg-none=1 => FAIL |
| plain | webkitscrollbar | FAIL | 7 | @H webkitscrollbar-r0=0 webkitscrollbar-r1=0 webkitscrollbar-r2=0 webkitscrollbar-r3=0 webkitscrollbar-r4=0 webkitscrollbar-r5=0 webkitscrollbar-r6=0 webkitscrollbar-r7=0 webkitscrollbar-r8=0 webkitscrollbar-r9=0 webkitscrollbar-r10=0 webkitscrollbar-r11=0 webkitscrollbar-r12=0 webkitscrollbar-r13=0 webkitscrollbar-r14=0 webkitscrollbar-r15=0 webkitscrollbar-r16=0 webkitscrollbar-r17=0 webkitscrollbar-r18=0 webkitscrollbar-r19=0 webkitscrollbar-r20=0 webkitscrollbar-r21=0 webkitscrollbar-r22=0 webkitscrollbar-r23=0 webkitscrollbar-r24=0 webkitscrollbar-r25=0 webkitscrollbar-r26=0 webkitscrollb |
| replay | inlinesvg | UNSCORED | 22 | UNSCORED, plain FAIL (FAIL: inlinesvg-once — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |
| replay | webkitscrollbar | UNSCORED | 14 | UNSCORED, plain FAIL (FAIL: webkitscrollbar-r0 webkitscrollbar-r1 webkitscrollbar-r2 webkitscrollbar-r3 webkitscrollbar-r4 webkitscrollbar-r5 webkitscrollbar-r6 webkitscrollbar-r7 webkitscrollbar-r8 webkitscrollbar-r9 webk) |

passes, with seconds:
plain:zoom(6) plain:svgclientrects(8) plain:objectposition(8) plain:flowborder(7) plain:xheight(7) plain:svguse(6) plain:svgres(8) plain:svgattr(4) replay:zoom(96) plain:overscroll(9) plain:scrollmargin(9) plain:svgtext(13) plain:inputparts(6) plain:svgtransformable(5) plain:fragxml(7) plain:scrollbars(4) plain:svgimagepaint(6) replay:svgtext(107) 
