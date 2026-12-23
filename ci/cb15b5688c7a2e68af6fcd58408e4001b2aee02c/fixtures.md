# native fixture documents
revision: cb15b5688c7a2e68af6fcd58408e4001b2aee02c
run: https://github.com/NDevTK/APIClient/actions/runs/51240319668 attempt 1

- plain ABORT(134): 1
- plain PASS: 12

BROKEN HERE: passes, or is not there, at main e0aa982981a68f76cfc5d4aa78fd9f49c4aa6aa6:
* plain:tablehints ABORT(134)

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | tablehints | ABORT(134) | 4 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/used_value.c:1163","reason":"<tbody> (display `table-row-group`): a ROW GROUP box's used height, which CSS 2.1 §17.5.3 Table height algorithms DECLINES TO DEFINE in its own words: \"CSS 2.1 does not define the meaning of 'height' on row groups.\" This is therefore NOT a missing algorithm and must not be built as one — it is a case with no answer in this standard, and a number returned here would be this engine deciding it. WHAT CSS 2.1 DOES SAY about the box is where it sits: §17.5 Visual layout of table cont |

passes, with seconds:
plain:embeddedhints(5) plain:docreferrer(5) plain:fitcontrol(6) plain:anontable(4) plain:personact(5) plain:namealias(4) plain:quirkhints(4) plain:floatbfc(5) plain:pocaddr(5) plain:flowhints(8) plain:cssui(5) plain:anoncell(4) 
