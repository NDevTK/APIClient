# native fixture documents
revision: 202b6e164024b32976f55b6ca9a0f03b9b0ec25f
run: https://github.com/NDevTK/APIClient/actions/runs/51416784646 attempt 1

- plain PASS: 19
- replay PASS: 4
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* replay:personslowrelay UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | personslowrelay | UNSCORED | 14 | UNSCORED, plain FAIL (FAIL: ps-relay-order — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:childunseen(6) plain:personscroll(6) plain:personact(6) plain:personfragment(5) plain:persontype(7) plain:scrollahead(6) plain:keptwrite(9) plain:actorder(20) plain:reopen(4) plain:deferstarve(29) replay:personleave(14) replay:personrelay(30) replay:actorderrelay(310) plain:personslow(6) plain:childkept(6) plain:personpointer(6) plain:personwheel(6) plain:personleave(6) plain:keptread(6) plain:framescroll(7) plain:repaint(5) plain:framestarve(26) replay:refireact(27) 
