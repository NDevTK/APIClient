# native fixture documents
revision: 3271fe2d8ebee2cac59ae93088fe0ad9cac9c6dd
run: https://github.com/NDevTK/APIClient/actions/runs/51460314849 attempt 1

- plain ABORT(134): 1
- plain PASS: 12
- replay PASS: 3
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* plain:backface ABORT(134)
* replay:backface UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | backface | ABORT(134) | 21 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_transform_matrix.c:684","reason":"css-transforms-1 §2's current transformation matrix reached an SVG element under another one, whose matrix is in its parent's user coordinate system. BUILD SVG 2 §8.2 \"Computing the equivalent transform of an SVG viewport\" for each viewport-establishing ancestor and the chain from the outermost svg's content box, with SVG 2 §4.4.2 \"Interface SVGGraphicsElement\"'s getCTM over the same chain"} |
| replay | backface | UNSCORED | 146 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/css/css_transform_matrix.c:684","reason":"css-transforms-1 §2's current transformation matrix reached an SVG element under an) |

passes, with seconds:
plain:displaylock(20) plain:transform3d(22) plain:displaylockpaint(23) plain:scrollarea(15) plain:framefocus(17) plain:attrsink(38) replay:displaylockauto(107) plain:joincompose(7) plain:preserve3d(7) plain:isolation(7) plain:displaylockauto(12) plain:scrollicb(6) plain:csstransition(7) replay:displaylock(26) replay:attrsink(472) 
