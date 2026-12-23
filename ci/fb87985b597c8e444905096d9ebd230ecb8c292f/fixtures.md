# native fixture documents
revision: fb87985b597c8e444905096d9ebd230ecb8c292f
run: https://github.com/NDevTK/APIClient/actions/runs/51244703826 attempt 1

- plain ABORT(134): 1
- plain PASS: 23

BROKEN HERE: passes, or is not there, at main 5c83384f136465f9003407635f8259db9e5185b9:
* plain:linebreaks ABORT(134)

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | linebreaks | ABORT(134) | 6 | @WHY {"phase":"assert","cond":"f->bands_n == f->line_bands","at":"engine/host/browser/core/layout/line_box.c:1797","reason":"<div> (display `block`): a line box with one of its run's own floats beside it is too narrow for its first piece of content. BUILD CSS 2.2 §9.5's shift of the line box with that float placed again at its new top"} |

passes, with seconds:
plain:valignline(4) plain:linefloat(5) plain:prewrap(7) plain:floatheld(5) plain:staticinline(5) plain:texttransform(5) plain:caretkeys(6) plain:undokeys(6) plain:gridtext(4) plain:personact(3) plain:textrest(23) plain:bidiorder(5) plain:floatshift(6) plain:innertext(6) plain:tablehints(7) plain:phrasingbreak(5) plain:inlinesplit(7) plain:cssui(7) plain:richkeys(7) plain:namealias(5) plain:textsizeadjust(4) plain:flextext(7) plain:longline(21) 
