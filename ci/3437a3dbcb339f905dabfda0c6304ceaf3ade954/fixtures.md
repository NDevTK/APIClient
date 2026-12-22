# native fixture documents
revision: 3437a3dbcb339f905dabfda0c6304ceaf3ade954
run: https://github.com/NDevTK/APIClient/actions/runs/51137297121 attempt 1

- plain FAIL: 1
- plain PASS: 3
- plain TIMEOUT: 4

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | candbase | TIMEOUT | 420 | @H cbase-fired=0 => INCOMPLETE |
| plain | forkenumq | TIMEOUT | 420 | @H forkenumq-forin=0 => INCOMPLETE |
| plain | freshrun | TIMEOUT | 420 | @H observed-fresh-code=0 => INCOMPLETE |
| plain | hostarm | FAIL | 43 | @H host-example-first=0 => FAIL |
| plain | refireclickmsg | TIMEOUT | 420 | @H rc-fired=0 rc-refired=0 rc-unasked=0 => INCOMPLETE |

passes, with seconds:
plain:rxworker(319) plain:actstimer(20) plain:childremoverest(339) 
