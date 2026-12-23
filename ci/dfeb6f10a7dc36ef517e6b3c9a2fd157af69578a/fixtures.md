# native fixture documents
revision: dfeb6f10a7dc36ef517e6b3c9a2fd157af69578a
run: https://github.com/NDevTK/APIClient/actions/runs/51336423891 attempt 1

- plain FAIL: 1
- plain PASS: 19
- replay FAIL: 1
- replay PASS: 1

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:scrollextent FAIL
* replay:framescroll FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | scrollextent | FAIL | 10 | @H scrollextent-r0=1 scrollextent-r1=1 scrollextent-r2=1 scrollextent-r3=1 scrollextent-r4=1 scrollextent-r5=1 scrollextent-r6=1 scrollextent-r7=1 scrollextent-r8=1 scrollextent-r9=1 scrollextent-r10=1 scrollextent-r11=1 scrollextent-r12=1 scrollextent-r13=1 scrollextent-r14=1 scrollextent-r15=1 scrollextent-r16=1 scrollextent-r17=1 scrollextent-r18=1 scrollextent-r19=1 scrollextent-r20=1 scrollextent-r21=1 scrollextent-r22=1 scrollextent-r23=1 scrollextent-r24=1 scrollextent-r25=1 scrollextent-r26=1 scrollextent-r27=1 scrollextent-r28=1 scrollextent-r29=1 scrollextent-r30=1 scrollextent-r31=1 |
| replay | framescroll | FAIL | 21 | FAIL — ram OK; park OK; resume FAIL (exit null); same FAIL (exit null); slice FAIL (exit null) |

passes, with seconds:
plain:domscroll(7) plain:framescroll(9) plain:sticky(10) plain:transformpaint(12) plain:scrollflex(8) plain:scrollfrac(9) plain:scrollroot(9) plain:overflowclip(7) plain:ioask(7) plain:inlineshift(6) replay:sticky(66) plain:personwheel(6) plain:framemoves(6) plain:scrollarea(8) plain:flexscroll(8) plain:fixedscroll(7) plain:listbox(7) plain:bgimage(11) plain:scrollrest(23) plain:ioclip(19) 
