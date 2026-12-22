# native fixture documents
revision: 4ee379c0a443a53ac533680adb08bb1a6f1fd6fe
run: https://github.com/NDevTK/APIClient/actions/runs/51133945914 attempt 1

- plain ABORT(134): 1
- plain PASS: 5

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | fileparseworker | ABORT(134) | 1 | @E {"phase":"assert","cond":"unreachable","at":"engine/host/test_forced.c:3673","reason":"`--doc fileparseworker` names no document of this fixture; `--list-docs` prints the members"} |

passes, with seconds:
plain:recordkind(4) plain:worker(5) plain:workererror(2) plain:cspworker(3) plain:rxworker(131) 
