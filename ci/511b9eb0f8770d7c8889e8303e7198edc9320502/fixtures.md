# native fixture documents
revision: 511b9eb0f8770d7c8889e8303e7198edc9320502
run: https://github.com/NDevTK/APIClient/actions/runs/51430983261 attempt 1

- plain PASS: 19
- replay FAIL: 1
- replay PASS: 4

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* replay:personrelay FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | personrelay | FAIL | 23 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/block_flow.c:3263","reason":"CSS 2.1 §9.4.1 \"Block formatting contexts\"' stack contribution #1 of <div> (display `bl); park OK; resume OK; same OK; slice OK |

passes, with seconds:
plain:personact(4) plain:childunseen(4) plain:personscroll(4) plain:personfragment(4) plain:persontype(4) plain:keptread(4) plain:framescroll(6) plain:actorder(16) plain:repaint(5) plain:framestarve(23) replay:personleave(14) replay:actorderrelay(252) plain:personpointer(6) plain:personslow(6) plain:childkept(7) plain:personwheel(8) plain:personleave(7) plain:persontraverse(8) plain:keptwrite(6) plain:scrollahead(4) plain:deferstarve(26) replay:personslowrelay(14) replay:refireact(27) 
