# native fixture documents
revision: bcd15a4598ebbc2454d61a376276778d7a5b22de
run: https://github.com/NDevTK/APIClient/actions/runs/51163474470 attempt 1

- plain ABORT(134): 2
- plain FAIL: 1
- plain PASS: 15
- replay FAIL: 1
- replay PASS: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | clickhash | ABORT(134) | 4 | @WHY {"phase":"assert","cond":"!top    out->w_top - out->w_min <= wfq_accounted_spread(out) + 1e-9","at":"engine/host/solver/flow.c:9619","reason":"the WFQ census reports an order spread wider than the term ranges it reports can account for — flow_weight has a term this census cannot see, so every reading taken from it (which term is ordering the frontier, whether the aging is measuring one flow or all of them) is a statement about an instrument rather than about the run"} |
| plain | idbkpinject | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"!top    out->w_top - out->w_min <= wfq_accounted_spread(out) + 1e-9","at":"engine/host/solver/flow.c:9619","reason":"the WFQ census reports an order spread wider than the term ranges it reports can account for — flow_weight has a term this census cannot see, so every reading taken from it (which term is ordering the frontier, whether the aging is measuring one flow or all of them) is a statement about an instrument rather than about the run"} |
| plain | salekeep | FAIL | 10 | @H sale-keep-same-record=0 => FAIL |
| replay | paattach | FAIL | 12 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"pending_get_int(e, PEND_DUE) == reply_trail_due(reply_trail_row_of(f->trail, pending_get_int(e, PEND_SLOT)))","at":"engine/host/solver/engine.c:992","reason":"a replay r); park OK; resume FAIL (@WHY {"phase":"assert","cond":"coord < 0    coord >= f->resume_pc.framed_work","at":"engine/host/solver/flow.c:2649","reason":"a rebuilt member's replayed path made a move at framed work 387, before t); slice FAIL (@WHY {"phase":"assert","cond":"!flow_in_prefix(f)","at":"engine/host/solver/engine.c:15541","reason":"a replay at path work 934 below its par |

passes, with seconds:
plain:forkenumq(5) plain:envarm(5) plain:actstimer(17) plain:orphanlist(4) plain:hostarm(33) plain:recordrank(40) plain:candbase(61) replay:ownsplit(14) plain:splitunits(5) plain:freshrun(6) plain:refireclickmsg(7) plain:paattach(5) plain:absentarm(7) plain:storearm(7) plain:messaging(6) plain:ownsplit(3) replay:forkenumq(193) 
