# native fixture documents
revision: 29e7f493bd0e037fdb3d41e62f8d2c7e49885a5d
run: https://github.com/NDevTK/APIClient/actions/runs/51349657190 attempt 1

- plain ABORT(134): 3
- plain FAIL: 3
- plain PASS: 16
- NO ROW: 2

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:framescroll ABORT(134)
* plain:frameviewport FAIL
* plain:lazyimg FAIL
* plain:personscroll FAIL
* plain:scrollbars ABORT(134)
* plain:scrollrest ABORT(134)

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | framescroll | ABORT(134) | 9 | @WHY {"phase":"assert","cond":"false","at":"engine/host/browser/core/rendering/rendering.c:664","reason":"frame 6, its window at (0, 3) and 7 scroll containers at theirs, does not draw what painting the document there does, first at device pixel (540, 272): a mark of it reads a scroll position its place (core/paint/paint_property_tree_builder.h) does not move by and is not bound to it (display_list_bind_scroll)"} |
| plain | frameviewport | FAIL | 13 | @H fv-container-content-box=0 fv-container-resize=1 => FAIL |
| plain | lazyimg | FAIL | 30 | @H lazy-img-in-view=1 lazy-img-margin=0 lazy-img-scroll=1 lazy-img-eager-change=1 => FAIL |
| plain | personscroll | FAIL | 6 | @H personscroll-0=0 personscroll-1=1 personscroll-2=1 personscroll-3=0 personscroll-4=0 personscroll-5=1 personscroll-6=1 personscroll-7=1 personscroll-8=1 personscroll-9=1 personscroll-10=1 personscroll-11=1 personscroll-12=1 personscroll-13=1 personscroll-14=1 personscroll-15=1 personscroll-16=1 personscroll-17=1 personscroll-18=1 personscroll-19=1 personscroll-20=1 personscroll-21=0 personscroll-22=1 => FAIL |
| plain | scrollbars | ABORT(134) | 7 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/mint_examples.c:183","reason":"engine/host/solver/concolic.c:13841 minted the identity 1:s25:{viewport#1@0}clientWidth with the example `1265`, and this path minted it before with `1280` — one identity names two values, so a branch over the second is decided by the first's answer. Build: the identity holds every operand the value is a function of, by value where the operation reads the operand's value"} |
| plain | scrollrest | ABORT(134) | 18 | @E {"phase":"assert","cond":"v != NULL","at":"engine/host/browser/core/layout/sizing_context.c:73","reason":"a layout job's sizing contexts could not grow"} |
| plain | ioclip | NO ROW | | |
| plain | listbox | NO ROW | | |

passes, with seconds:
plain:personwheel(9) plain:scrollextent(10) plain:scrollarea(16) plain:clientextent(19) plain:scrollroot(6) plain:fragmenttarget(10) plain:gridintrinsic(7) plain:domscroll(5) plain:personpointer(6) plain:sticky(8) plain:scrollbarwidth(6) plain:scrollicb(7) plain:framemoves(7) plain:fitcontrol(6) plain:scrollrestore(6) plain:flexscroll(5) 
