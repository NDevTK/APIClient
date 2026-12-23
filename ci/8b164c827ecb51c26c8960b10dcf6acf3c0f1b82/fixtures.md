# native fixture documents
revision: 8b164c827ecb51c26c8960b10dcf6acf3c0f1b82
run: https://github.com/NDevTK/APIClient/actions/runs/51332802751 attempt 1

- plain PASS: 18
- replay FAIL: 2
- replay PASS: 2

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* replay:cssclip FAIL
* replay:domscroll FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | cssclip | FAIL | 25 | FAIL — ram FAIL (FAIL: css-clip-fork — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic); park OK; resume OK; same OK; slice OK |
| replay | domscroll | FAIL | 17 | FAIL — ram OK; park OK; resume OK; same FAIL (FAIL: resumed-doc (refused 0, armed 17, met 11, left 0, at rest 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H ); slice OK |

passes, with seconds:
plain:domscroll(16) plain:cssclip(20) plain:framescroll(21) plain:transformpaint(22) plain:overflowclip(18) plain:cssfilter(17) plain:listmarker(18) plain:svgimagepaint(19) plain:hiddenpaint(26) replay:roundedclip(37) replay:transformpaint(114) plain:fixedscroll(6) plain:personwheel(6) plain:framemoves(6) plain:roundedclip(6) plain:tablepaint(7) plain:clippath(8) plain:bgimage(11) plain:framestands(5) plain:maskimage(12) 
