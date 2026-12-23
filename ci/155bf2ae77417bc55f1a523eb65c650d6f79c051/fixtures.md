# native fixture documents
revision: 155bf2ae77417bc55f1a523eb65c650d6f79c051
run: https://github.com/NDevTK/APIClient/actions/runs/51344353246 attempt 1

- plain ABORT(134): 12
- plain FAIL: 2
- plain PASS: 8
- plain TIMEOUT: 2

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:cssclip ABORT(134)
* plain:fixedscroll ABORT(134)
* plain:framemoves ABORT(134)
* plain:framescroll ABORT(134)
* plain:ioclip ABORT(134)
* plain:iothreshold ABORT(134)
* plain:listbox TIMEOUT
* plain:overflowclip ABORT(134)
* plain:personpointer ABORT(134)
* plain:personscroll ABORT(134)
* plain:scrollarea ABORT(134)
* plain:scrollbars TIMEOUT
* plain:scrollbarwidth FAIL
* plain:scrollicb FAIL
* plain:scrollrest ABORT(134)
* plain:sticky ABORT(134)

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | cssclip | ABORT(134) | 17 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_style_declaration.c:5196","reason":"an element's style was read under a resting drive without a cssom_style_ask that answered it, so its author match runs whole inside one step. The reading step asks the style first (for a box tree step, core/layout/box_tree.h's ask mode) and rests on \"not yet\""} |
| plain | fixedscroll | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_style_declaration.c:5196","reason":"an element's style was read under a resting drive without a cssom_style_ask that answered it, so its author match runs whole inside one step. The reading step asks the style first (for a box tree step, core/layout/box_tree.h's ask mode) and rests on \"not yet\""} |
| plain | framemoves | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/layout_job.c:1055","reason":"engine/host/browser/core/layout/scroll_bars.c:259 drives css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #4 of <html> (display `block`) in place, outside every layout body, so the step machine whose resting drive is open cannot rest there (open: css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #4 of <html> (display `block`) (suspended)). BUILD that read as an ask under the step's resting drive"} |
| plain | framescroll | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"fp_origin_agrees(el, cb, p)","at":"engine/host/browser/core/layout/flow_position.c:1229","reason":"CSS 2 §10.1's second case puts this box's border-box origin at its containing block's origin plus that block's leading border and padding plus §9.4.1's stack position, and CSS 2.2 §9.4.3 \"Relative positioning\" then SHIFTS that point by this box's own used `left` and `top`; the point this pass recorded for it no longer satisfies that equation — recorded (0, 30). The FOUR operands come from four places: the containing block's own recorded point, core/layout/blo |
| plain | ioclip | ABORT(134) | 42 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/layout_job.c:1055","reason":"engine/host/browser/core/layout/scroll_bars.c:259 drives css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #3 of <html> (display `block`) in place, outside every layout body, so the step machine whose resting drive is open cannot rest there (open: css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #3 of <html> (display `block`) (suspended)). BUILD that read as an ask under the step's resting drive"} |
| plain | iothreshold | ABORT(134) | 12 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/layout_job.c:1055","reason":"engine/host/browser/core/layout/scroll_bars.c:259 drives css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #4 of <html> (display `block`) in place, outside every layout body, so the step machine whose resting drive is open cannot rest there (open: css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #4 of <html> (display `block`) (suspended)). BUILD that read as an ask under the step's resting drive"} |
| plain | listbox | TIMEOUT | 420 | @H listbox-size=0 listbox-style=0 listbox-items=0 listbox-drop=1 listbox-look=1 listbox-parse=1 listbox-fork-size=1 listbox-fork-item=1 => INCOMPLETE |
| plain | overflowclip | ABORT(134) | 17 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_style_declaration.c:5196","reason":"an element's style was read under a resting drive without a cssom_style_ask that answered it, so its author match runs whole inside one step. The reading step asks the style first (for a box tree step, core/layout/box_tree.h's ask mode) and rests on \"not yet\""} |
| plain | personpointer | ABORT(134) | 19 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_style_declaration.c:5196","reason":"an element's style was read under a resting drive without a cssom_style_ask that answered it, so its author match runs whole inside one step. The reading step asks the style first (for a box tree step, core/layout/box_tree.h's ask mode) and rests on \"not yet\""} |
| plain | personscroll | ABORT(134) | 19 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_property_consumer.c:346","reason":"a page declares `scrollbar-width`, which this engine accepts and nothing applies, so the declaration has no effect. Build the effect in the component that owns it and name that component in core/css/css_property_consumer.c"} |
| plain | scrollarea | ABORT(134) | 10 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/layout_job.c:1055","reason":"engine/host/browser/core/layout/scroll_bars.c:259 drives css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #3 of <html> (display `block`) in place, outside every layout body, so the step machine whose resting drive is open cannot rest there (open: css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #3 of <html> (display `block`) (suspended)). BUILD that read as an ask under the step's resting drive"} |
| plain | scrollbars | TIMEOUT | 420 | @H scrollbars-r0=0 scrollbars-r1=0 scrollbars-r2=0 scrollbars-r3=0 scrollbars-r4=0 scrollbars-r5=0 scrollbars-r6=0 scrollbars-r7=0 scrollbars-r8=0 scrollbars-r9=0 scrollbars-r10=0 scrollbars-r11=0 scrollbars-r12=0 scrollbars-r13=0 scrollbars-r14=0 scrollbars-r15=0 scrollbars-r16=0 scrollbars-r17=0 scrollbars-r18=0 scrollbars-r19=0 scrollbars-r20=0 scrollbars-r21=0 scrollbars-r22=0 scrollbars-r23=0 scrollbars-r24=0 scrollbars-r25=0 scrollbars-r26=0 scrollbars-r27=0 scrollbars-r28=0 scrollbars-r29=0 scrollbars-r30=0 scrollbars-r31=0 scrollbars-r32=0 scrollbars-r33=0 scrollbars-r34=0 scrollbars-r |
| plain | scrollbarwidth | FAIL | 16 | @H scrollbar-width-property=0 scrollbar-width-fork=1 => FAIL |
| plain | scrollicb | FAIL | 17 | @H scrolling-area-icb-excluded=0 => FAIL |
| plain | scrollrest | ABORT(134) | 13 | @E {"phase":"assert","cond":"v != NULL","at":"engine/host/browser/core/layout/sizing_context.c:73","reason":"a layout job's sizing contexts could not grow"} |
| plain | sticky | ABORT(134) | 21 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/layout_job.c:1055","reason":"engine/host/browser/core/layout/scroll_bars.c:259 drives css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #4 of <html> (display `block`) in place, outside every layout body, so the step machine whose resting drive is open cannot rest there (open: css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #4 of <html> (display `block`) (suspended)). BUILD that read as an ask under the step's resting drive"} |

passes, with seconds:
plain:personwheel(6) plain:scrollextent(6) plain:clientextent(14) plain:pointercap(5) plain:controlpaint(5) plain:domscroll(18) plain:formcontrols(17) plain:mouseselect(17) 
