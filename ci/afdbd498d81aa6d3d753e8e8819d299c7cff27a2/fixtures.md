# native fixture documents
revision: afdbd498d81aa6d3d753e8e8819d299c7cff27a2
run: https://github.com/NDevTK/APIClient/actions/runs/51144402310 attempt 1

- plain TIMEOUT: 1
- replay UNSCORED: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | leanacts | TIMEOUT | 420 | @H la-fired=1 la-needed-acts=0 => INCOMPLETE |
| replay | leanacts | UNSCORED | 566 | UNSCORED, plain unscored (timed out at 120 s) |

passes, with seconds:

