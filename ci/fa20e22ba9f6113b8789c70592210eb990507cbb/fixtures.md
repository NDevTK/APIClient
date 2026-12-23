# native fixture documents
revision: fa20e22ba9f6113b8789c70592210eb990507cbb
run: https://github.com/NDevTK/APIClient/actions/runs/51454503948 attempt 1

- plain ABORT(134): 1
- plain FAIL: 1
- plain PASS: 11
- replay FAIL: 1
- replay PASS: 1
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* plain:backface ABORT(134)
* plain:displaylock FAIL
* replay:backface UNSCORED
* replay:displaylock UNSCORED
* replay:displaylockauto FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | backface | ABORT(134) | 8 | @WHY {"phase":"assert","cond":"so_is_positioned(el)    so_is_root_element(lxb_dom_interface_node(el))    css_transform_creates_context(el)    so_containment_applies(el)    so_will_change_position(el)    so_effect_forms(el)","at":"engine/host/browser/core/paint/stacking_order.c:302","reason":"<div> (display `block`): CSS 2.1 §9.9.1's stack level was asked of a box that has none. `z-index`'s own \"Applies to:\" line is \"positioned elements\", and §9.9.1 says the same thing where it defines the concept — \"Each positioned box in a given stacking context has an integer stack level\" — so a  |
| plain | displaylock | FAIL | 7 | @H displaylock-t0=1 displaylock-t1=1 displaylock-t2=1 displaylock-t3=1 displaylock-t4=1 displaylock-t5=1 displaylock-t6=1 displaylock-t7=1 displaylock-t8=1 displaylock-t9=1 displaylock-t10=0 displaylock-t11=1 displaylock-t12=1 displaylock-t13=1 displaylock-t14=1 displaylock-t15=1 displaylock-t16=1 displaylock-t17=1 displaylock-t18=1 displaylock-t19=1 displaylock-i0=1 displaylock-i1=1 displaylock-i2=1 displaylock-s0=1 displaylock-v0=1 displaylock-v1=1 displaylock-v2=1 displaylock-v3=1 displaylock-v4=1 displaylock-v5=1 displaylock-v6=1 displaylock-v7=1 displaylock-v8=1 displaylock-v9=1 displaylo |
| replay | backface | UNSCORED | 135 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"so_is_positioned(el)    so_is_root_element(lxb_dom_interface_node(el))    css_transform_creates_context(el)    so_containment_applies(el)    so_will_change_position(el) ) |
| replay | displaylock | UNSCORED | 32 | UNSCORED, plain FAIL (FAIL: displaylock-t10 — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |
| replay | displaylockauto | FAIL | 49 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"!thread_work_residency_open()","at":"engine/host/browser/core/layout/layout_job.c:1635","reason":"a residency span answered a layout question the job's path never paid f); park OK; resume OK; same OK; slice OK |

passes, with seconds:
plain:transform3d(8) plain:displaylockpaint(8) plain:textcontents(5) plain:scrollarea(7) plain:framefocus(6) plain:joincompose(9) plain:preserve3d(11) plain:isolation(13) plain:displaylockauto(18) plain:scrollicb(10) plain:csstransition(8) replay:joincompose(25) 
