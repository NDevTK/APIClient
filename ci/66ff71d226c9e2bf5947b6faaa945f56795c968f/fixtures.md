# native fixture documents
revision: 66ff71d226c9e2bf5947b6faaa945f56795c968f
run: https://github.com/NDevTK/APIClient/actions/runs/51319761194 attempt 1

- plain PASS: 18
- replay FAIL: 1
- replay PASS: 4

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* replay:framemoves FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | framemoves | FAIL | 17 | FAIL — ram OK; park OK; resume FAIL (exit null); same FAIL (exit null); slice FAIL (exit null) |

passes, with seconds:
plain:framemoves(5) plain:fixedscroll(5) plain:framepaint(5) plain:svgimagepaint(6) plain:hitorder(4) plain:bidiorder(4) plain:cssfilter(5) plain:textjustify(4) plain:scrollroot(3) replay:keptstate(20) replay:observerrest(50) plain:framestands(3) plain:paintroot(3) plain:paintrest(4) plain:hitevery(4) plain:textwrap(4) plain:clippath(5) plain:bgimage(9) plain:personwheel(4) plain:mouseselect(4) replay:paintrest(15) replay:layoutshed(136) 
