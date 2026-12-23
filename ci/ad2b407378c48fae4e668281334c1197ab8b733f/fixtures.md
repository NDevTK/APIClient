# native fixture documents
revision: ad2b407378c48fae4e668281334c1197ab8b733f
run: https://github.com/NDevTK/APIClient/actions/runs/51371172237 attempt 1

- plain ABORT(134): 1
- plain PASS: 18
- replay NOT: 1
- replay PASS: 3
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* plain:gridrowmin ABORT(134)
* replay:gridrowmin UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | gridrowmin | ABORT(134) | 7 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/grid_track.c:1038","reason":"<div> (display `grid`) is a grid container with an indefinite height whose rows may exceed its `max-height`, against which css-grid-1 §11.6 and §11.7 redo their step. BUILD that redo"} |
| replay | framescroll | NOT | 18 | NOT REPLAYED — ram OK; park OK; resume unscored (not asked: no pick reached the residue); same unscored (not asked: no pick reached the residue); slice unscored (not asked: no pick reached the residue) |
| replay | gridrowmin | UNSCORED | 14 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/grid_track.c:1038","reason":"<div> (display `grid`) is a grid container with an indefinite height whose rows may excee) |

passes, with seconds:
plain:colwrap(9) plain:personscroll(10) plain:domscroll(7) plain:frameviewport(8) plain:clientextent(16) plain:phrasingbreak(6) plain:webfont(9) plain:scrollrest(40) plain:ioclip(50) replay:colwrap(27) replay:scrollbars(32) replay:clientextent(127) plain:sheettransition(5) plain:scrollbars(5) plain:gridintrinsic(5) plain:framescroll(6) plain:scrollicb(4) plain:flexscroll(5) plain:listbox(6) plain:lazyimg(6) plain:sticky(5) 
