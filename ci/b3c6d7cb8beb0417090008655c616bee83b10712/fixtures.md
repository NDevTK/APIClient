# native fixture documents
revision: b3c6d7cb8beb0417090008655c616bee83b10712
run: https://github.com/NDevTK/APIClient/actions/runs/51436061258 attempt 1

- plain PASS: 13
- replay FAIL: 3
- replay PASS: 8

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* replay:ioask FAIL
* replay:observerrest FAIL
* replay:pagerun FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | ioask | FAIL | 57 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"r.path != NULL    r.left != NULL    g_flows_n == 0","at":"engine/host/solver/flow.c:3382","reason":"no member is of the page's own run and none was seen to leave it"}); same FAIL (@WHY {"phase":"assert","cond":"r.path != NULL    r.left != NULL    g_flows_n == 0","at":"engine/host/solver/flow.c:3382","reason":"no member is of the page's own run and none was seen to leave it"}); slice FAIL (@WHY {"phase":"assert","cond":"r.path != NULL    r.left != NULL    g_flows_n == 0","at":"engine/host/solver/flow.c:3382","reason":"no memb |
| replay | observerrest | FAIL | 76 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"r.path != NULL    r.left != NULL    g_flows_n == 0","at":"engine/host/solver/flow.c:3382","reason":"no member is of the page's own run and none was seen to leave it"}); same FAIL (@WHY {"phase":"assert","cond":"r.path != NULL    r.left != NULL    g_flows_n == 0","at":"engine/host/solver/flow.c:3382","reason":"no member is of the page's own run and none was seen to leave it"}); slice FAIL (@WHY {"phase":"assert","cond":"r.path != NULL    r.left != NULL    g_flows_n == 0","at":"engine/host/solver/flow.c:3382","reason":"no memb |
| replay | pagerun | FAIL | 48 | FAIL — ram OK; park OK; resume OK; same FAIL (@WHY {"phase":"assert","cond":"at >= 0","at":"engine/host/test_forced.c:11650","reason":"the engine awaits a send this zone never kept: GET\t\tscript\tderived\tunpinned\tundriven\tsame-origin\tcors\ts); slice OK |

passes, with seconds:
plain:cascforkderived(18) plain:pagerun(21) plain:themeread(21) plain:cascfork(21) plain:keptstep(13) plain:csstransition(18) plain:objectposition(17) replay:themeread(47) replay:csstransition(78) replay:keptclass(52) replay:resizerender(41) plain:cascforkview(15) plain:themeclass(15) plain:css(16) plain:ownrun(26) plain:animclock(11) plain:transitionevents(13) replay:cascfork(40) replay:themeclass(43) replay:transitionstart(49) replay:secondpage(37) 
