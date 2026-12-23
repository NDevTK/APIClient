# native fixture documents
revision: 2921648c732e233d0fb74f688889a96d8adca2c7
run: https://github.com/NDevTK/APIClient/actions/runs/51297585320 attempt 1

- plain PASS: 17
- replay FAIL: 1
- replay PASS: 6

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* replay:observerrest FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | observerrest | FAIL | 40 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"out->site_work - (g_running ? g_running->site_banked : 0) == out->charged_work && out->compile_work + out->frameless_work <= out->charged_work","at":"engine/host/solver/); same FAIL (@WHY {"phase":"assert","cond":"out->site_work - (g_running ? g_running->site_banked : 0) == out->charged_work && out->compile_work + out->frameless_work <= out->charged_work","at":"engine/host/solver/); slice OK |

passes, with seconds:
plain:keptread(4) plain:keptstep(5) plain:cqsheetrest(5) plain:layoutshed(5) plain:sheetrest(6) plain:textwrap(5) plain:flexwrap(5) plain:tablepaint(6) plain:percentheight(4) replay:cssparsetwin(29) replay:textrest(73) replay:layoutshed(136) plain:cqdrive(13) plain:fixedscroll(15) plain:srccontainer(17) plain:keptwrite(20) plain:gridsizing(14) plain:inlineflex(13) plain:transitionevents(12) plain:adoptrest(80) replay:keptstate(61) replay:transitionhidden(65) replay:clientextent(134) 
