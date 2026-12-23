# native fixture documents
revision: 62ea6426b639295e2937530fdf7218fe7abac1cf
run: https://github.com/NDevTK/APIClient/actions/runs/51322793547 attempt 1

- plain PASS: 12
- replay FAIL: 1
- replay PASS: 5

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* replay:declwake FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | declwake | FAIL | 135 | FAIL — ram unscored (timed out at 120 s); park OK; resume OK; same FAIL (FAIL: resumed-doc (refused 0, armed 31, met 30, left 0, at rest 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H ); slice OK |

passes, with seconds:
plain:reopen(5) plain:messaging(6) plain:msgorigin(7) plain:storedread(3) plain:declwake(3) plain:scrollrest(14) replay:reopen(23) replay:messaging(135) replay:msgorigin(216) plain:framemoves(4) plain:stateattack(5) plain:msghost(5) plain:msgchain(5) plain:uncaught(4) plain:worker(3) replay:msgchain(31) replay:msghost(307) 
