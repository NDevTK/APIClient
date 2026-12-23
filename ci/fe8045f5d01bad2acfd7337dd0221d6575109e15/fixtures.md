# native fixture documents
revision: fe8045f5d01bad2acfd7337dd0221d6575109e15
run: https://github.com/NDevTK/APIClient/actions/runs/51450489621 attempt 1

- plain PASS: 5
- replay FAIL: 1
- replay PASS: 6
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* replay:headerlist FAIL
* replay:ownrun UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | headerlist | FAIL | 22 | FAIL — ram FAIL (FAIL: header-list-reads — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic); park OK; resume OK; same OK; slice OK |
| replay | ownrun | UNSCORED | 603 | UNSCORED, plain unscored (timed out at 120 s) |

passes, with seconds:
plain:fetchreply(16) plain:headerlist(18) plain:secondpage(18) replay:headerkey(59) replay:chainwrite(87) replay:refirexhr(151) plain:headerkey(4) plain:firstvisit(4) replay:pagerun(22) replay:declwake(24) replay:msgorigin(75) 
