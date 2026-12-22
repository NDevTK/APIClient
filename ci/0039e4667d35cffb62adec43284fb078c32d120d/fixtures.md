# native fixture documents
revision: 0039e4667d35cffb62adec43284fb078c32d120d
run: https://github.com/NDevTK/APIClient/actions/runs/51103954921 attempt 1

- plain ABORT(134): 1
- plain FAIL: 2
- plain PASS: 5
- replay UNSCORED: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | personact | FAIL | 4 | @H pa-acts-numbered=0 pa-click=0 => FAIL |
| plain | personpointer | ABORT(134) | 362 | @WHY flow graph: a held suffix's frame is read onto a caller closure other than the one its other chains stand on — the base's function is named by the settle while another chain holds the suffix (engine/qjs/quickjs.c:52871) |
| plain | webfont | FAIL | 18 | @H wf-format=1 wf-source=1 wf-range=1 wf-weight=1 wf-metrics=0 wf-canvas=1 wf-fork-first=1 wf-fork-second=1 => FAIL |
| replay | personpointer | UNSCORED | 553 | UNSCORED, plain unscored (timed out at 120 s) |
| replay | webfont | UNSCORED | 204 | UNSCORED, plain FAIL (FAIL: wf-metrics — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:framefocusin(5) plain:refireact(6) plain:personrelay(4) plain:framefocus(3) plain:refire(5) 
