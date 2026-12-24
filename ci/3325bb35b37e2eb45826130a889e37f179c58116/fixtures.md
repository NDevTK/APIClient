# native fixture documents
revision: 3325bb35b37e2eb45826130a889e37f179c58116
run: https://github.com/NDevTK/APIClient/actions/runs/51488039372 attempt 1

- plain ABORT(134): 1
- plain PASS: 14

BROKEN HERE: passes, or is not there, at main 527dd92fd9b4211250c09b8452fa10ac84006ac2:
* plain:planepatch ABORT(134)

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | planepatch | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_transform_matrix.c:686","reason":"css-transforms-1 §2's current transformation matrix reached an SVG element under another one, whose matrix is in its parent's user coordinate system. BUILD SVG 2 §8.2 \"Computing the equivalent transform of an SVG viewport\" for each viewport-establishing ancestor and the chain from the outermost svg's content box, with SVG 2 §4.4.2 \"Interface SVGGraphicsElement\"'s getCTM over the same chain"} |

passes, with seconds:
plain:keptanim(7) plain:keptclass(8) plain:framescroll(9) plain:animclock(7) plain:indivtransform(5) plain:fixedscroll(5) plain:iothreshold(5) plain:framepatch(6) plain:framemoves(7) plain:keptstate(8) plain:scrollbars(8) plain:getanims(6) plain:hitevery(6) plain:csstransition(5) 
