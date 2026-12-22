# native fixture documents
revision: 57ead8e0bc62933a5e1deebaf23bea7b915f1983
run: https://github.com/NDevTK/APIClient/actions/runs/51163329540 attempt 1

- plain ABORT(134): 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | caretkeys,mouseselect,clipboardkeys,undokeys,enterkey,persontype,personact,personpointer | ABORT(134) | 0 | @E {"phase":"assert","cond":"unreachable","at":"engine/host/test_forced.c:3713","reason":"`--doc caretkeys,mouseselect,clipboardkeys,undokeys,enterkey,persontype,personact,personpointer` names no document of this fixture; `--list-docs` prints the members"} |

passes, with seconds:

