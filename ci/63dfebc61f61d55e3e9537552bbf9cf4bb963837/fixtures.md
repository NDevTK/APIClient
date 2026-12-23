# native fixture documents
revision: 63dfebc61f61d55e3e9537552bbf9cf4bb963837
run: https://github.com/NDevTK/APIClient/actions/runs/51417167618 attempt 1

- plain ABORT(134): 1
- plain PASS: 17

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* plain:varshorthand ABORT(134)

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | varshorthand | ABORT(134) | 11 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/flow_position.c:80","reason":"<p> (display `block`), computed `writing-mode` `vertical-rl`: this box's computed `writing-mode` is not `horizontal-tb`, so its BLOCK FLOW DIRECTION is not downwards and its inline axis is not horizontal — css-writing-modes-4 §3.2 \"Block Flow Direction: the writing-mode property\" gives `vertical-rl` and `sideways-rl` a right-to-left block flow and `vertical-lr` and `sideways-lr` a left-to-right one. CSS 2 §9.4.1's two rules are written in the PHYSICAL axes of a horizontal-tb mo |

passes, with seconds:
plain:longline(28) plain:flextext(21) plain:agentatomic(50) plain:textcontents(16) plain:inlinecontext(19) plain:scrollrest(76) plain:scrollbars(15) plain:clientextent(22) plain:deepnest(127) plain:scrollarea(8) plain:htmlrest(11) plain:blocklead(13) plain:gencontent(6) plain:tablews(7) plain:scrollbarkept(7) plain:agentatomic(15) plain:ioclip(52) 
