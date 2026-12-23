# native fixture documents
revision: b9443981df2db86bc492524e0f5ee8c9060cdbe2
run: https://github.com/NDevTK/APIClient/actions/runs/51456413769 attempt 1

- plain ABORT(134): 1
- plain PASS: 12
- replay FAIL: 2
- replay PASS: 1
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* plain:backface ABORT(134)
* replay:attrsink FAIL
* replay:backface UNSCORED
* replay:displaylockauto FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | backface | ABORT(134) | 12 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_style_declaration.c:5266","reason":"an element's style was read under a resting drive without a cssom_style_ask that answered it, so its author match runs whole inside one step. The reading step asks the style first (for a box tree step, core/layout/box_tree.h's ask mode) and rests on \"not yet\""} |
| replay | attrsink | FAIL | 371 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/used_value.c:5872","reason":"CSS 2.1 §6.1.3 \"Used values\"' used box-model length `width` of <body> (display `block`)); park OK; resume unscored (timed out at 120 s); same unscored (timed out at 120 s); slice OK |
| replay | backface | UNSCORED | 140 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_style_declaration.c:5266","reason":"an element's style was read under a resting drive without a cssom_style_ask that ) |
| replay | displaylockauto | FAIL | 60 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/used_value.c:2613","reason":"CSS 2.1 §10.1 \"Definition of 'containing block'\"' extent of a containing block #1 of <d); park OK; resume OK; same OK; slice OK |

passes, with seconds:
plain:transform3d(11) plain:displaylock(13) plain:displaylockpaint(14) plain:framefocus(9) plain:scrollarea(11) plain:attrsink(31) plain:preserve3d(4) plain:joincompose(4) plain:isolation(5) plain:scrollicb(3) plain:displaylockauto(7) plain:csstransition(4) replay:displaylock(21) 
