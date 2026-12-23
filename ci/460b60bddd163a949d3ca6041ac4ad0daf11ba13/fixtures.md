# native fixture documents
revision: 460b60bddd163a949d3ca6041ac4ad0daf11ba13
run: https://github.com/NDevTK/APIClient/actions/runs/51272490737 attempt 1

- plain ABORT(134): 1
- plain PASS: 18
- plain TIMEOUT: 1
- replay FAIL: 1
- replay PASS: 1
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* plain:percentheight ABORT(134)
* plain:shadowstyle TIMEOUT
* replay:percentheight UNSCORED
* replay:shadowstyle UNSCORED
* replay:transitionevents FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | percentheight | ABORT(134) | 13 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/used_value.c:5710","reason":"CSS 2.1 §6.1.3 \"Used values\"' used box-model length `height` of <div> (display `block`) is its own input: the identical question is already open 8 entries down the job's stack, so there is no fixed point to reach. The stack, top first: CSS 2.1 §10.1 \"Definition of 'containing block'\"' extent of a containing block #2 of <i> (display `block`) <- CSS 2.1 §10.4 \"Minimum and maximum widths: 'min-width' and 'max-width'\"'/§10.7's final pass #4 of <i> (display `block`) (suspended) < |
| plain | shadowstyle | TIMEOUT | 420 | @H shadow-style-start=1 shadow-style-unslot=1 shadow-style-none=0 shadow-style-images=1 => INCOMPLETE |
| replay | percentheight | UNSCORED | 29 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/used_value.c:5710","reason":"CSS 2.1 §6.1.3 \"Used values\"' used box-model length `height` of <div> (display `block`)) |
| replay | shadowstyle | UNSCORED | 388 | UNSCORED, plain unscored (timed out at 120 s) |
| replay | transitionevents | FAIL | 45 | FAIL — ram OK; park OK; resume OK; same FAIL (@WHY {"phase":"assert","cond":"pending_get_int(e, PEND_DUE) == reply_trail_due(reply_trail_row_of(f->trail, pending_get_int(e, PEND_SLOT)))","at":"engine/host/solver/engine.c:1014","reason":"a replay ); slice FAIL (@WHY {"phase":"assert","cond":"!flow_in_prefix(f)","at":"engine/host/solver/engine.c:16077","reason":"a replay at path work 5041 below its parked coordinate 5043 rests with nothing to run but an arriv) |

passes, with seconds:
plain:flexratio(13) plain:csstransition(16) plain:flexnest10(14) plain:flextable(16) plain:flexpctratio(15) plain:flexabspseudo(13) plain:flexwide(14) plain:varfont(13) plain:flexwrap(5) plain:fontstyle(6) plain:transitionevents(6) plain:flexreplaced(6) plain:gridreplaced(5) plain:flexcolcb(6) plain:flexscroll(5) plain:gridnest8(5) plain:contentsflex(5) plain:aspectratio(19) replay:fontstyle(21) 
