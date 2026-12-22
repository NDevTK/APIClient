# native fixture documents
revision: 2da576e4d738c5e8ab4f77ac5c002c3b2332c0a5
run: https://github.com/NDevTK/APIClient/actions/runs/51109950173 attempt 1

- plain ABORT(134): 2
- plain PASS: 9
- plain TIMEOUT: 1
- replay PASS: 1
- replay UNSCORED: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | navigation | TIMEOUT | 421 | @H sandbox-fetch=0 sandbox-fetch-detached=0 hostreq=1 hostreq-fork=1 nav-open=1 nav-door=0 flow-jar=0 realm-timeline=0 flow-jar-fork=0 time-origin-deferred=1 root-jar=1 blank-pin=1 proxy-sop=0 xdoc-read=0 xdoc-job=0 iframe-nav=0 realm-reclaim=0 route-seed=0 hist-state-symbols=0 nav-state-symbols=0 => INCOMPLETE |
| plain | operation | ABORT(134) | 3 | @E {"phase":"assert","cond":"n < cap","at":"engine/host/test_forced_rows.c:257","reason":"the address pattern `\"url\":\"/opr/gql\"` matched more endpoint records than there are (grade, drive mark) pairs for one statement to be evidence at, so this walk would write past the caller's array. The surplus records differ by METHOD or by PARAM SET and are OTHER REQUESTS, which no row asking this address may be answered by — ask them apart"} |
| plain | orphan | ABORT(134) | 71 | @WHY {"phase":"assert","cond":"flow_count() - flow_cold_count() <= 1","at":"engine/host/solver/engine.c:19356","reason":"headroom for 5975467936 bytes met the floor with 2683 resident members still in the frontier (live 104847952, footprint 3645943808) — a sale was refused, or the freed memory cannot form page-sized blocks"} |
| replay | operation | UNSCORED | 25 | UNSCORED, plain FAIL (@H operation=0 => INCOMPLETE) |

passes, with seconds:
plain:recordkind(5) plain:fetchreply(7) replay:recordkind(33) plain:requestsite(12) plain:lochashpath(12) plain:grouppay(3) plain:navdest(4) plain:forms(5) plain:histframe(4) plain:bodydoors(5) 
