# native fixture documents
revision: 5aef46e431d00970d7b01c471d56df8257558af3
run: https://github.com/NDevTK/APIClient/actions/runs/51230888476 attempt 1

- plain FAIL: 2
- plain PASS: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | docreferrer | FAIL | 17 | @H document-referrer=0 => FAIL |
| plain | pocaddr | FAIL | 14 | @H pa-ref-fired=0 pa-ref-attack=0 pa-name-fired=1 pa-name-attack=1 pa-hash-fired=1 pa-hash-attack=1 pa-hash-navigation=1 pa-query-fired=1 pa-query-attack=1 => FAIL |

passes, with seconds:
plain:personact(16) plain:nrhop(17) 
