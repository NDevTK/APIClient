# native fixture documents
revision: 11a82a2d12a4f2d1db42feedc1aa159fad833d85
run: https://github.com/NDevTK/APIClient/actions/runs/51105257454 attempt 1

- plain ABORT(134): 4
- plain PASS: 18
- replay PASS: 1
- replay UNSCORED: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | modules | ABORT(134) | 396 | @WHY {"phase":"assert","cond":"flow_count() - flow_cold_count() <= 1","at":"engine/host/solver/engine.c:19356","reason":"headroom for 3971665888 bytes met the floor with 294 resident members still in the frontier (live 336918400, footprint 3571994624) — a sale was refused, or the freed memory cannot form page-sized blocks"} |
| plain | navigation | ABORT(134) | 136 | @WHY {"phase":"assert","cond":"JS_IsObject(pv)    JS_IsNull(pv)","at":"engine/host/solver/engine.c:7123","reason":"a fetch reply arrived as something other than the host's reply record — qjs_provide parses the trusted zone's JSON, and a bare string here is a host still delivering only bytes"} |
| plain | operation | ABORT(134) | 4 | @E {"phase":"assert","cond":"n < cap","at":"engine/host/test_forced_rows.c:257","reason":"the address pattern `\"url\":\"/opr/gql\"` matched more endpoint records than there are (grade, drive mark) pairs for one statement to be evidence at, so this walk would write past the caller's array. The surplus records differ by METHOD or by PARAM SET and are OTHER REQUESTS, which no row asking this address may be answered by — ask them apart"} |
| plain | orphan | ABORT(134) | 77 | @WHY {"phase":"assert","cond":"flow_count() - flow_cold_count() <= 1","at":"engine/host/solver/engine.c:19356","reason":"headroom for 5975467968 bytes met the floor with 2683 resident members still in the frontier (live 104853984, footprint 3645751296) — a sale was refused, or the freed memory cannot form page-sized blocks"} |
| replay | operation | UNSCORED | 19 | UNSCORED, plain FAIL (@H operation=0 => INCOMPLETE) |

passes, with seconds:
plain:scriptload(19) plain:websocket(20) plain:forms(21) plain:recordkind(21) replay:requestsite(29) plain:requestsite(6) plain:formchain(6) plain:scripts(6) plain:evsrc(6) plain:xhrtext(10) plain:grouppay(10) plain:messaging(10) plain:candbase(9) plain:lazyimg(19) plain:checkclick(5) plain:svgres(21) plain:linkimage(5) plain:bodydoors(6) plain:fetchreply(7) 
