# native fixture documents
revision: 007c9ba24f911a6002aa4abc24c3c24ec195973c
run: https://github.com/NDevTK/APIClient/actions/runs/51491928712 attempt 1

- plain ABORT(134): 1
- plain PASS: 14

BROKEN HERE: passes, or is not there, at main 527dd92fd9b4211250c09b8452fa10ac84006ac2:
* plain:framepatch ABORT(134)

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | framepatch | ABORT(134) | 6 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_transform_matrix.c:686","reason":"css-transforms-1 §2's current transformation matrix reached an SVG element under another one, whose matrix is in its parent's user coordinate system. BUILD SVG 2 §8.2 \"Computing the equivalent transform of an SVG viewport\" for each viewport-establishing ancestor and the chain from the outermost svg's content box, with SVG 2 §4.4.2 \"Interface SVGGraphicsElement\"'s getCTM over the same chain"} |

passes, with seconds:
plain:keptanim(8) plain:keptclass(8) plain:framescroll(8) plain:planepatch(9) plain:indivtransform(6) plain:animclock(7) plain:iothreshold(7) plain:fixedscroll(9) plain:keptstate(6) plain:scrollbars(7) plain:framemoves(7) plain:getanims(5) plain:hitevery(6) plain:csstransition(6) 
