# native fixture documents
revision: 03ecb281281cc66a11560d7bcb80204f307a4bd2
run: https://github.com/NDevTK/APIClient/actions/runs/51177600944 attempt 1

- plain FAIL: 1
- plain PASS: 1
- replay PASS: 1
- replay UNSCORED: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | namedcb | FAIL | 4 | @H named-callback=0 => FAIL |
| replay | namedcb | UNSCORED | 18 | UNSCORED, plain FAIL (FAIL: named-callback — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:recordkind(5) replay:recordkind(113) 
