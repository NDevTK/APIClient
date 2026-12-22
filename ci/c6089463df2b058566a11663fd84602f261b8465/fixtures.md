# native fixture documents
revision: c6089463df2b058566a11663fd84602f261b8465
run: https://github.com/NDevTK/APIClient/actions/runs/51101392798 attempt 1

- plain ABORT(134): 3
- plain PASS: 18
- plain TIMEOUT: 1
- replay PASS: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | modules | ABORT(134) | 239 | @E {"phase":"assert","cond":"js","at":"engine/host/test_forced.c:11743","reason":"the fixture could not render the result document — its verdict AND its completion moment are both functions of that one string, so the run can neither report nor decide it is finished"} |
| plain | navigation | TIMEOUT | 420 | @H sandbox-fetch=0 sandbox-fetch-detached=0 hostreq=1 hostreq-fork=1 nav-open=1 nav-door=0 flow-jar=0 realm-timeline=0 flow-jar-fork=0 time-origin-deferred=1 root-jar=1 blank-pin=1 proxy-sop=0 xdoc-read=0 xdoc-job=0 iframe-nav=0 realm-reclaim=0 route-seed=0 hist-state-symbols=0 nav-state-symbols=0 => INCOMPLETE |
| plain | orphan | ABORT(134) | 23 | @E {"phase":"assert","cond":"js","at":"engine/host/test_forced.c:11743","reason":"the fixture could not render the result document — its verdict AND its completion moment are both functions of that one string, so the run can neither report nor decide it is finished"} |
| plain | recipe | ABORT(134) | 0 | @E {"phase":"assert","cond":"unreachable","at":"engine/host/test_forced.c:3658","reason":"`--doc recipe` names no document of this fixture; `--list-docs` prints the members"} |

passes, with seconds:
plain:recordkind(9) plain:scripts(9) plain:formchain(10) plain:evsrc(10) replay:requestsite(21) plain:requestsite(5) plain:xhrtext(5) plain:messaging(6) replay:recordkind(36) plain:grouppay(7) plain:candbase(14) plain:lazyimg(28) plain:checkclick(3) plain:svgres(21) plain:bodydoors(3) plain:linkimage(4) plain:fetchreply(5) plain:scriptload(12) plain:forms(12) plain:websocket(12) 
