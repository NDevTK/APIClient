# native fixture documents
revision: 8052d615c6b6466874804e22c0b85e6cdaf6e910
run: https://github.com/NDevTK/APIClient/actions/runs/51178996529 attempt 1

- plain FAIL: 1
- plain PASS: 3
- replay UNSCORED: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | namedcb | FAIL | 8 | @H named-callback=0 => FAIL |
| replay | namedcb | UNSCORED | 28 | UNSCORED, plain FAIL (FAIL: named-callback — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:operation(9) plain:parseblock(5) plain:recordkind(5) 
