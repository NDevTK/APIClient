# native fixture documents
revision: 92f720b4196ba1a6f06cf0706d6edc1f20f5abb0
run: https://github.com/NDevTK/APIClient/actions/runs/51148589889 attempt 1

- plain ABORT(134): 1
- plain PASS: 10
- replay PASS: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | hrefpropose | ABORT(134) | 1 | @E {"phase":"assert","cond":"unreachable","at":"engine/host/test_forced.c:3700","reason":"`--doc hrefpropose` names no document of this fixture; `--list-docs` prints the members"} |

passes, with seconds:
plain:lochashpath(5) plain:navdest(5) plain:recordkind(6) plain:worker(7) plain:forms(5) replay:recordkind(43) plain:operation(12) plain:cspworker(13) plain:histframe(14) plain:fetchreply(19) plain:scripts(10) replay:operation(26) 
