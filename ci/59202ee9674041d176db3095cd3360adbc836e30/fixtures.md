# native fixture documents
revision: 59202ee9674041d176db3095cd3360adbc836e30
run: https://github.com/NDevTK/APIClient/actions/runs/51256767666 attempt 1

- plain PASS: 19
- replay FAIL: 1
- replay PASS: 2

BROKEN HERE: passes, or is not there, at main e765d34323e47360a53ffc9f13563c318ee6c29b:
* replay:personpointer FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | personpointer | FAIL | 14 | FAIL — ram OK; park OK; resume FAIL (exit null); same FAIL (exit null); slice FAIL (exit null) |

passes, with seconds:
plain:personpointer(4) plain:actspress(4) plain:keptstate(5) plain:keptwrite(8) plain:pointerevents(4) plain:mouseselect(7) plain:listbox(8) plain:getanims(4) plain:sheetblock(3) plain:fragmenttarget(6) replay:keptstate(21) replay:listbox(117) plain:keptread(5) plain:keptstep(5) plain:pagepress(5) plain:popbutton(6) plain:typedstyle(4) plain:csstransition(8) plain:adoptedsheets(6) plain:webfont(9) plain:pointercap(12) 
