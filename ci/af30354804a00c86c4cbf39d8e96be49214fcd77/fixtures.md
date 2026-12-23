# native fixture documents
revision: af30354804a00c86c4cbf39d8e96be49214fcd77
run: https://github.com/NDevTK/APIClient/actions/runs/51396335582 attempt 1

- plain ABORT(134): 9
- plain FAIL: 1
- plain PASS: 6
- plain TIMEOUT: 1
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* plain:clientextent ABORT(134)
* plain:flowborder FAIL
* plain:gridcontain ABORT(134)
* plain:scrollbargutter ABORT(134)
* plain:scrollbarkept ABORT(134)
* plain:scrollbars ABORT(134)
* plain:scrollmargin TIMEOUT
* plain:subgrid ABORT(134)
* plain:svgtext ABORT(134)
* plain:webkitscrollbar ABORT(134)
* plain:zoom ABORT(134)
* replay:subgrid UNSCORED
* replay:webkitscrollbar UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | clientextent | ABORT(134) | 20 | @E {"phase":"assert","cond":"css_cascade_record_is_held()","at":"engine/host/browser/core/css/css_computed_value.c:5057","reason":"a computed value was asked with no layout job holding a cascade record. Its caller is a layout or cascade reader that is not a step machine owning a job; BUILD it as one (enter the job before the read), as CSSOM VIEW §6's members in core/dom/element_view.c do"} |
| plain | flowborder | FAIL | 18 | @H flowborder-s0=1 flowborder-s1=1 flowborder-s2=0 flowborder-s3=0 flowborder-s4=0 flowborder-s5=0 flowborder-s6=1 flowborder-s7=1 flowborder-s8=1 flowborder-s9=1 flowborder-s10=1 flowborder-s11=1 flowborder-s12=1 flowborder-s13=1 flowborder-s14=1 flowborder-s15=1 flowborder-s16=1 flowborder-s17=1 flowborder-s18=1 flowborder-s19=1 flowborder-s20=1 flowborder-s21=0 flowborder-s22=1 flowborder-s23=0 flowborder-s24=1 flowborder-s25=1 flowborder-s26=1 flowborder-s27=1 flowborder-m0=1 flowborder-m1=1 flowborder-m2=1 flowborder-m3=1 flowborder-m4=0 flowborder-m5=1 flowborder-m6=1 flowborder-m7=1 flo |
| plain | gridcontain | ABORT(134) | 17 | @WHY {"phase":"assert","cond":"left == 0","at":"engine/host/browser/core/layout/layout_job.c:1729","reason":"the body of css-grid-1 §11.3 \"Track Sizing Algorithm\"' tracks of one axis #6 of <div> (display `grid`) missed a read with 720 bytes live that no record keeps and no scratch block holds: a frame between it and the read holds a block an unwind loses (layout_job_scratch_alloc), or a record was written outside a commit (layout_job_commit_begin)"} |
| plain | scrollbargutter | ABORT(134) | 20 | @E {"phase":"assert","cond":"css_cascade_record_is_held()","at":"engine/host/browser/core/css/css_computed_value.c:5057","reason":"a computed value was asked with no layout job holding a cascade record. Its caller is a layout or cascade reader that is not a step machine owning a job; BUILD it as one (enter the job before the read), as CSSOM VIEW §6's members in core/dom/element_view.c do"} |
| plain | scrollbarkept | ABORT(134) | 12 | @E {"phase":"assert","cond":"css_cascade_record_is_held()","at":"engine/host/browser/core/css/css_computed_value.c:5057","reason":"a computed value was asked with no layout job holding a cascade record. Its caller is a layout or cascade reader that is not a step machine owning a job; BUILD it as one (enter the job before the read), as CSSOM VIEW §6's members in core/dom/element_view.c do"} |
| plain | scrollbars | ABORT(134) | 20 | @E {"phase":"assert","cond":"css_cascade_record_is_held()","at":"engine/host/browser/core/css/css_computed_value.c:5057","reason":"a computed value was asked with no layout job holding a cascade record. Its caller is a layout or cascade reader that is not a step machine owning a job; BUILD it as one (enter the job before the read), as CSSOM VIEW §6's members in core/dom/element_view.c do"} |
| plain | scrollmargin | TIMEOUT | 421 | @H scrollmargin-c0=1 scrollmargin-c1=1 scrollmargin-c2=1 scrollmargin-c3=1 scrollmargin-c4=1 scrollmargin-c5=1 scrollmargin-c6=1 scrollmargin-c7=1 scrollmargin-c8=1 scrollmargin-c9=1 scrollmargin-c10=1 scrollmargin-c11=1 scrollmargin-c12=1 scrollmargin-c13=1 scrollmargin-c14=1 scrollmargin-c15=1 scrollmargin-c16=1 scrollmargin-c17=1 scrollmargin-c18=1 scrollmargin-c19=1 scrollmargin-c20=1 scrollmargin-c21=1 scrollmargin-c22=1 scrollmargin-c23=1 scrollmargin-c24=1 scrollmargin-c25=1 scrollmargin-c26=1 scrollmargin-c27=1 scrollmargin-sh=1 scrollmargin-lg=1 scrollmargin-rtl=1 scrollmargin-sup=1 s |
| plain | subgrid | ABORT(134) | 18 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/grid_placement.c:201","reason":"<p> (display `block`) is placed before the explicit grid's first line, which css-grid-1 §8.5 meets by adding implicit tracks at the start. BUILD those tracks"} |
| plain | svgtext | ABORT(134) | 18 | @WHY {"phase":"assert","cond":"uas <= 1","at":"engine/host/browser/core/css/css_cascaded_style.c:269","reason":"`display`: the UA sheet's type rows declare it 2 times across its css-logical-1 §4 group pair on one element; give the table an order over its rows and pass it as the declaration position"} |
| plain | webkitscrollbar | ABORT(134) | 18 | @E {"phase":"assert","cond":"css_cascade_record_is_held()","at":"engine/host/browser/core/css/css_computed_value.c:5057","reason":"a computed value was asked with no layout job holding a cascade record. Its caller is a layout or cascade reader that is not a step machine owning a job; BUILD it as one (enter the job before the read), as CSSOM VIEW §6's members in core/dom/element_view.c do"} |
| plain | zoom | ABORT(134) | 18 | @E {"phase":"assert","cond":"css_cascade_record_is_held()","at":"engine/host/browser/core/css/css_computed_value.c:5057","reason":"a computed value was asked with no layout job holding a cascade record. Its caller is a layout or cascade reader that is not a step machine owning a job; BUILD it as one (enter the job before the read), as CSSOM VIEW §6's members in core/dom/element_view.c do"} |
| replay | subgrid | UNSCORED | 36 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/grid_placement.c:201","reason":"<p> (display `block`) is placed before the explicit grid's first line, which css-grid-) |
| replay | webkitscrollbar | UNSCORED | 35 | UNSCORED, plain FAIL (@H webkitscrollbar-r0=0 webkitscrollbar-r1=0 webkitscrollbar-r2=0 webkitscrollbar-r3=0 webkitscrollbar-r4=0 webkitscrollbar-r5=0 webkitscrollbar-r6=0 webkitscrollbar-r7=0 webkitscrollbar-r8=0 webkitsc) |

passes, with seconds:
plain:personleave(20) plain:personscroll(21) plain:overscroll(20) plain:personpointer(19) plain:scrollbarcolor(21) plain:objectposition(20) 
