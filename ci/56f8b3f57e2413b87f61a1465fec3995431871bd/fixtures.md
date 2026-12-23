# native fixture documents
revision: 56f8b3f57e2413b87f61a1465fec3995431871bd
run: https://github.com/NDevTK/APIClient/actions/runs/51404190873 attempt 1

- plain ABORT(134): 1
- plain FAIL: 1
- plain PASS: 10
- plain TIMEOUT: 1
- replay PASS: 2
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* plain:subgrid FAIL
* plain:svgtext TIMEOUT
* plain:zoom ABORT(134)
* replay:subgrid UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | subgrid | FAIL | 5 | @H subgrid-r0=0 subgrid-r1=0 subgrid-r2=1 subgrid-r3=1 subgrid-r4=1 subgrid-r5=1 subgrid-r6=1 subgrid-r7=1 subgrid-r8=1 subgrid-r9=1 subgrid-r10=0 subgrid-r11=1 subgrid-r12=0 subgrid-r13=1 subgrid-r14=1 subgrid-r15=1 subgrid-r16=1 subgrid-r17=1 subgrid-r18=0 subgrid-r19=1 subgrid-r20=0 subgrid-r21=1 subgrid-r22=1 subgrid-r23=1 subgrid-r24=1 subgrid-r25=1 subgrid-r26=1 subgrid-r27=1 subgrid-r28=1 subgrid-r29=1 subgrid-r30=1 subgrid-r31=1 subgrid-r32=1 subgrid-r33=1 subgrid-r34=0 subgrid-r35=1 subgrid-r36=1 subgrid-r37=1 subgrid-r38=1 subgrid-r39=1 subgrid-r40=1 subgrid-r41=1 subgrid-r42=1 subgr |
| plain | svgtext | TIMEOUT | 420 | @H svgtext-plain=0 svgtext-middle=0 svgtext-end=0 svgtext-origin=0 svgtext-list=0 svgtext-shift=0 svgtext-percent=0 svgtext-error=0 svgtext-tspan=0 svgtext-nearest=0 svgtext-chunks=0 svgtext-turn=0 svgtext-turns=0 svgtext-space=0 svgtext-kept=0 svgtext-break=0 svgtext-db-auto=0 svgtext-db-middle=0 svgtext-db-central=0 svgtext-db-hanging=0 svgtext-db-mathematical=0 svgtext-db-ideographic=0 svgtext-db-text-before-edge=0 svgtext-db-text-after-edge=0 svgtext-ab=0 svgtext-ab-tspan=0 svgtext-sub=0 svgtext-super=0 svgtext-spacing=0 svgtext-size=0 svgtext-scale=0 svgtext-hidden=0 svgtext-rtl=0 svgtext |
| plain | zoom | ABORT(134) | 6 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/scrolling_area.c:684","reason":"text run's parent <i> (display `contents`), walk root <html> (display `block`): CSSOM View §2's scrolling area takes the extreme over \"all of the element's descendants' boxes\", and this run's box is on the line boxes of a context not folded: a `contents` parent's run is on its box parent's (css-display-3 §2.5's splice). BUILD the fold of that context where the walk reaches the box that establishes it"} |
| replay | subgrid | UNSCORED | 19 | UNSCORED, plain FAIL (FAIL: subgrid-r0 subgrid-r1 subgrid-r10 subgrid-r12 subgrid-r18 subgrid-r20 subgrid-r34 subgrid-p subgrid-s — that is the whole of what this run left unanswered; each named row states its own claim wh) |

passes, with seconds:
plain:cellpercent(5) plain:scrollmargin(5) plain:scrollbargutter(5) plain:flowborder(4) plain:cellalign(4) plain:valignbox(5) replay:webkitscrollbar(20) replay:cellpercent(22) plain:xheight(7) plain:webkitscrollbar(8) plain:gridcontain(6) plain:tablerows(6) 
