# native fixture documents
revision: 1b9ff7c7a3d8228ee4940d123f31e58a5d9c26d1
run: https://github.com/NDevTK/APIClient/actions/runs/51248639086 attempt 1

- plain ABORT(134): 1
- plain PASS: 15

BROKEN HERE: passes, or is not there, at main 63d2429edaa4bb3c5cdcfe096efe2d7749ca76eb:
* plain:lineclamp ABORT(134)

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | lineclamp | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/block_flow.c:1558","reason":"CSS 2 §9.4.1's vertical placement was asked for a box CSS 2.2 §9.2.1.1 puts INSIDE an anonymous block box: it is an inline-level child of a block container that also holds a block-level box, so its position is a position ALONG a line box in that anonymous box's inline formatting context and not a distance down §9.4.1's stack. core/layout/flow_position.c takes an inline-level box out through its own section before asking — the same discrepancy the all-inline container asserts one  |

passes, with seconds:
plain:cssui(9) plain:gridtext(9) plain:caretkeys(9) plain:phrasingbreak(5) plain:valignline(5) plain:flowhints(5) plain:longline(23) plain:flextext(9) plain:richkeys(9) plain:innertext(4) plain:undokeys(7) plain:tablehints(5) plain:linebreaks(20) plain:linefloat(5) plain:textrest(32) 
