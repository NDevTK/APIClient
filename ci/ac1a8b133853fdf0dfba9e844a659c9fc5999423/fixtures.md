# native fixture documents
revision: ac1a8b133853fdf0dfba9e844a659c9fc5999423
run: https://github.com/NDevTK/APIClient/actions/runs/51352004945 attempt 1

- plain FAIL: 5
- plain PASS: 17
- plain TIMEOUT: 2

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:framescroll FAIL
* plain:frameviewport FAIL
* plain:ioclip TIMEOUT
* plain:lazyimg FAIL
* plain:listbox TIMEOUT
* plain:scrollbars FAIL
* plain:scrollrest FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | framescroll | FAIL | 23 | @H frame-scroll=0 => FAIL |
| plain | frameviewport | FAIL | 25 | @H fv-container-content-box=0 fv-container-resize=1 => FAIL |
| plain | ioclip | TIMEOUT | 421 | @H io-scroll-margin=0 io-content-clip=0 io-root-rect=1 io-table-clip=0 io-no-box=1 => INCOMPLETE |
| plain | lazyimg | FAIL | 30 | @H lazy-img-in-view=1 lazy-img-margin=0 lazy-img-scroll=1 lazy-img-eager-change=1 => FAIL |
| plain | listbox | TIMEOUT | 420 | @H listbox-size=0 listbox-style=0 listbox-items=0 listbox-drop=1 listbox-look=1 listbox-parse=1 listbox-fork-size=1 listbox-fork-item=1 => INCOMPLETE |
| plain | scrollbars | FAIL | 17 | @H scrollbars-r0=1 scrollbars-r1=1 scrollbars-r2=1 scrollbars-r3=1 scrollbars-r4=1 scrollbars-r5=1 scrollbars-r6=1 scrollbars-r7=1 scrollbars-r8=1 scrollbars-r9=1 scrollbars-r10=1 scrollbars-r11=1 scrollbars-r12=1 scrollbars-r13=1 scrollbars-r14=1 scrollbars-r15=1 scrollbars-r16=1 scrollbars-r17=1 scrollbars-r18=1 scrollbars-r19=1 scrollbars-r20=1 scrollbars-r21=1 scrollbars-r22=1 scrollbars-r23=1 scrollbars-r24=1 scrollbars-r25=1 scrollbars-r26=1 scrollbars-r27=1 scrollbars-r28=0 scrollbars-r29=1 scrollbars-r30=1 scrollbars-r31=1 scrollbars-r32=1 scrollbars-r33=1 scrollbars-r34=1 scrollbars-r |
| plain | scrollrest | FAIL | 61 | @H scroll-into-view-rests=0 scroll-events-element=1 scroll-position-unobservable=1 => FAIL |

passes, with seconds:
plain:personwheel(19) plain:scrollextent(21) plain:scrollarea(22) plain:clientextent(30) plain:fragmenttarget(20) plain:scrollroot(15) plain:gridintrinsic(16) plain:domscroll(6) plain:personpointer(6) plain:personscroll(6) plain:sticky(8) plain:scrollbarwidth(6) plain:scrollicb(6) plain:framemoves(6) plain:fitcontrol(8) plain:scrollrestore(7) plain:flexscroll(4) 
