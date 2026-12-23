# native fixture documents
revision: b00286d6bce6f5ff284dc61ddb44386af5b671ca
run: https://github.com/NDevTK/APIClient/actions/runs/51264234445 attempt 1

- plain PASS: 3
- replay FAIL: 1
- replay PASS: 13

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* replay:routetimer FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | routetimer | FAIL | 32 | FAIL — ram OK; park OK; resume OK; same OK; slice FAIL (the park failed: @WHY {"phase":"assert","cond":"now <= held","at":"engine/host/solver/flow.c:2686","reason":"a rebuilt member's mark was read at path work 356, past 343 where its parked path held it, and its replay ha) |

passes, with seconds:
plain:parseblock(6) plain:framestarve(27) replay:cssfilter(55) replay:cownav(32) replay:embeddedhints(34) replay:resumeshapes(32) replay:replywake(220) replay:framestarve(304) plain:deferstarve(19) replay:drivenname(18) replay:replytimer(23) replay:tablepaint(25) replay:writeshapes(17) replay:parseblock(32) replay:rafcancel(17) replay:saledrive(131) 
