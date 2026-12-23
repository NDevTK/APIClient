# native fixture documents
revision: 122a1c147ca25fa54de9a75a7204db78c8d190ba
run: https://github.com/NDevTK/APIClient/actions/runs/51417921528 attempt 1

- plain PASS: 10
- replay FAIL: 1
- replay PASS: 3

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* replay:attrsink FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | attrsink | FAIL | 416 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"!thread_work_residency_open()","at":"engine/host/browser/core/layout/layout_job.c:1570","reason":"a residency span answered a layout question the job's path never paid f); park OK; resume unscored (timed out at 120 s); same unscored (timed out at 120 s); slice unscored (timed out at 120 s) |

passes, with seconds:
plain:routehash(5) plain:routeclean(5) plain:srcfragment(7) plain:cutboot(7) plain:attrsink(21) replay:srcfragment(21) plain:routekinds(5) plain:routeorders(5) plain:msgregexp(8) plain:routemessage(9) plain:hashsinks(5) replay:routemessage(71) replay:msgregexp(297) 
