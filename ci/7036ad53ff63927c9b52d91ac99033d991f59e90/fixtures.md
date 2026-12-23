# native fixture documents
revision: 7036ad53ff63927c9b52d91ac99033d991f59e90
run: https://github.com/NDevTK/APIClient/actions/runs/51400167802 attempt 1

- plain ABORT(134): 3
- plain FAIL: 4
- plain PASS: 13
- plain TIMEOUT: 1
- replay UNSCORED: 3

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* plain:cellpercent FAIL
* plain:scrollbargutter FAIL
* plain:scrollmargin TIMEOUT
* plain:subgrid ABORT(134)
* plain:svgtext ABORT(134)
* plain:webkitscrollbar FAIL
* plain:xheight FAIL
* plain:zoom ABORT(134)
* replay:cellpercent UNSCORED
* replay:subgrid UNSCORED
* replay:webkitscrollbar UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | cellpercent | FAIL | 8 | @H cellpercent-px=1 cellpercent-px-stretched=1 cellpercent-px-over=1 cellpercent-auto-td-tab200=1 cellpercent-auto-td-tab200-tall=0 cellpercent-tr-px=1 cellpercent-pct-tab200=1 cellpercent-pct-auto=1 cellpercent-pct-auto-stretched=1 cellpercent-pct-tab-min=0 cellpercent-auto-tab-min=0 cellpercent-pct-over=0 cellpercent-px-padded=1 cellpercent-px-borderbox=1 cellpercent-scroller=1 cellpercent-scroller-auto=1 cellpercent-nested=1 cellpercent-img=1 cellpercent-tab-in-td=1 cellpercent-tab-pct-of-auto=1 cellpercent-rowspan=1 cellpercent-min-pct-in-td=1 cellpercent-anon-cell=1 cellpercent-pct-cell-c |
| plain | scrollbargutter | FAIL | 10 | @H scrollbargutter-r0=1 scrollbargutter-r1=1 scrollbargutter-r2=1 scrollbargutter-r3=1 scrollbargutter-r4=1 scrollbargutter-r5=1 scrollbargutter-r6=1 scrollbargutter-r7=1 scrollbargutter-r8=1 scrollbargutter-r9=1 scrollbargutter-r10=1 scrollbargutter-r11=0 scrollbargutter-r12=1 scrollbargutter-r13=1 scrollbargutter-r14=1 scrollbargutter-r15=1 scrollbargutter-r16=1 scrollbargutter-r17=1 scrollbargutter-r18=1 scrollbargutter-r19=1 scrollbargutter-r20=1 scrollbargutter-r23=1 scrollbargutter-r24=1 scrollbargutter-r25=1 scrollbargutter-r26=1 scrollbargutter-r27=1 scrollbargutter-r28=1 scrollbargutt |
| plain | scrollmargin | TIMEOUT | 420 | @H scrollmargin-c0=1 scrollmargin-c1=1 scrollmargin-c2=1 scrollmargin-c3=1 scrollmargin-c4=1 scrollmargin-c5=1 scrollmargin-c6=1 scrollmargin-c7=1 scrollmargin-c8=1 scrollmargin-c9=1 scrollmargin-c10=1 scrollmargin-c11=1 scrollmargin-c12=1 scrollmargin-c13=1 scrollmargin-c14=1 scrollmargin-c15=1 scrollmargin-c16=1 scrollmargin-c17=1 scrollmargin-c18=1 scrollmargin-c19=1 scrollmargin-c20=1 scrollmargin-c21=1 scrollmargin-c22=1 scrollmargin-c23=1 scrollmargin-c24=1 scrollmargin-c25=1 scrollmargin-c26=1 scrollmargin-c27=1 scrollmargin-sh=1 scrollmargin-lg=1 scrollmargin-rtl=1 scrollmargin-sup=1 s |
| plain | subgrid | ABORT(134) | 8 | @E {"phase":"assert","cond":"over->len != NULL","at":"engine/host/browser/core/css/css_computed_value.c:4736","reason":"cssom: OOM collecting a shorthand's lengths"} |
| plain | svgtext | ABORT(134) | 6 | @WHY {"phase":"assert","cond":"css_shorthand_complete_for(name)","at":"engine/host/browser/core/css/css_computed_value.c:2051","reason":"`dominant-baseline`: a computed value was derived for a property whose SHORTHANDS are not all expanded by css_shorthand.c, so the cascade it reads may never have looked at the declaration that set it — a `margin: 0` two lines above a `margin-top` read is invisible, and the answer is a real number with nothing to say it is the initial value. Record THAT PROPERTY in css_shorthand_complete_for"} |
| plain | webkitscrollbar | FAIL | 6 | @H webkitscrollbar-r0=1 webkitscrollbar-r1=1 webkitscrollbar-r2=1 webkitscrollbar-r3=1 webkitscrollbar-r4=1 webkitscrollbar-r5=1 webkitscrollbar-r6=1 webkitscrollbar-r7=1 webkitscrollbar-r8=1 webkitscrollbar-r9=1 webkitscrollbar-r10=1 webkitscrollbar-r11=1 webkitscrollbar-r12=1 webkitscrollbar-r13=1 webkitscrollbar-r14=1 webkitscrollbar-r15=1 webkitscrollbar-r16=1 webkitscrollbar-r17=1 webkitscrollbar-r18=1 webkitscrollbar-r19=1 webkitscrollbar-r20=1 webkitscrollbar-r21=1 webkitscrollbar-r22=1 webkitscrollbar-r23=1 webkitscrollbar-r24=1 webkitscrollbar-r25=1 webkitscrollbar-r26=1 webkitscrollb |
| plain | xheight | FAIL | 5 | @H xheight-a=0 xheight-b=0 xheight-c=1 xheight-d=0 xheight-m=1 => FAIL |
| plain | zoom | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/dom/element_view.c:1554","reason":"CSSOM VIEW §6's getClientRects() step 2: an element with an associated SVG layout box answers with a single DOMRect describing \"the bounding box of the element as defined by the SVG specification\", SVG 2's object bounding box, which this engine does not lay out. Build it beside the CSS border box, in its own component"} |
| replay | cellpercent | UNSCORED | 27 | UNSCORED, plain FAIL (FAIL: cellpercent-auto-td-tab200-tall cellpercent-pct-tab-min cellpercent-auto-tab-min cellpercent-pct-over cellpercent-canvas-px-inline — that is the whole of what this run left unanswered; each name) |
| replay | subgrid | UNSCORED | 21 | UNSCORED, plain FAIL (@H subgrid-r0=0 subgrid-r1=0 subgrid-r2=0 subgrid-r3=0 subgrid-r4=0 subgrid-r5=0 subgrid-r6=0 subgrid-r7=0 subgrid-r8=0 subgrid-r9=0 subgrid-r10=0 subgrid-r11=0 subgrid-r12=0 subgrid-r13=0 subgrid-r14) |
| replay | webkitscrollbar | UNSCORED | 23 | UNSCORED, plain FAIL (FAIL: webkitscrollbar-w — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:objectposition(10) plain:scrollbarkept(7) plain:clientextent(18) plain:valignbox(5) plain:uasticky(6) plain:cellalign(5) plain:scrollbarcolor(7) plain:flowborder(8) plain:scrollbars(8) plain:gridcontain(8) plain:scrollahead(7) plain:tablerows(8) plain:sticky(10) 
