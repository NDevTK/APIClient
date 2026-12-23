# native fixture documents
revision: 1cd56084432468c8f2b63b74f57593fc1e5ea90d
run: https://github.com/NDevTK/APIClient/actions/runs/51434963195 attempt 1

- plain PASS: 9
- replay FAIL: 1

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* replay:webfont FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | webfont | FAIL | 23 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"costs[0] == costs[1]","at":"engine/host/browser/core/layout/layout_job.c:1331","reason":"CSS 2.1 §6.1.3 \"Used values\"' used box-model length `height` of <div> (display); park OK; resume FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_digest == f->resume_pc.stand_digest","at":"engine/host/solver/flow.c:2921","reason":"a member the cold tier rebuilt (replayed) reached its parked stand serie); same OK; slice FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_digest == f->resume_pc.stand_digest","at":"engine/host/solver/flow.c:2921","reason":"a m |

passes, with seconds:
plain:fontvariant(7) plain:fontload(7) plain:webfont(9) plain:inputparts(5) plain:svgtext(13) plain:textcontents(7) plain:xheight(7) plain:varfont(7) plain:fontstyle(7) 
