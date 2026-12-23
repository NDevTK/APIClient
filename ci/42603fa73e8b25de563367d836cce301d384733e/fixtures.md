# native fixture documents
revision: 42603fa73e8b25de563367d836cce301d384733e
run: https://github.com/NDevTK/APIClient/actions/runs/51458304805 attempt 1

- plain PASS: 3
- replay FAIL: 1

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* replay:webfont FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | webfont | FAIL | 79 | FAIL — ram OK; park OK; resume OK; same OK; slice OK; points FAIL (parked at event 83: @WHY {"phase":"assert","cond":"!g_rest_open","at":"engine/host/solver/rest_unit.c:165","reason":"a rest unit was opened inside another one — the bracket measures ONE unit's work against the scheduler') |

passes, with seconds:
plain:textcontents(8) plain:csident(11) plain:webfont(12) 
