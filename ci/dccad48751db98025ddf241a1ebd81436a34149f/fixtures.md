# native fixture documents
revision: dccad48751db98025ddf241a1ebd81436a34149f
run: https://github.com/NDevTK/APIClient/actions/runs/51254317513 attempt 1

- plain ABORT(134): 4
- plain PASS: 6
- replay FAIL: 3
- replay PASS: 2
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main e765d34323e47360a53ffc9f13563c318ee6c29b:
* plain:ceupsale ABORT(134)
* plain:errsale ABORT(134)
* plain:gcsale ABORT(134)
* plain:owedsale ABORT(134)
* replay:ioask FAIL
* replay:owedsale UNSCORED
* replay:pacedclock FAIL
* replay:writeshapes FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | ceupsale | ABORT(134) | 15 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7541","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| plain | errsale | ABORT(134) | 13 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7541","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| plain | gcsale | ABORT(134) | 12 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7541","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| plain | owedsale | ABORT(134) | 15 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7541","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| replay | ioask | FAIL | 55 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7541","reason":"a member enters the order's index standing in the other share's class — a writer of a fact); park OK; resume OK; same OK; slice OK |
| replay | owedsale | UNSCORED | 96 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7541","reason":"a member enters the order's index standing in the other share's class — a writer of a fact) |
| replay | pacedclock | FAIL | 80 | FAIL — ram OK; park OK; resume OK, https://x.test/api/pc-fork?at=7000 was asked for as derived unpinned undriven, milder than an uninterrupted run of 8848 events; same OK; slice FAIL (@WHY {"phase":"assert","cond":"f->resume_past < 2    (f->pc.marks & f->resume_pc.marks) == f->resume_pc.marks","at":"engine/host/solver/flow.c:2664","reason":"a rebuilt member ran on with the marks 0 ) |
| replay | writeshapes | FAIL | 43 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7541","reason":"a member enters the order's index standing in the other share's class — a writer of a fact); park OK; resume FAIL (@WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7541","reason":"a member enters the order's index standing in the other share's class — a writer of a fact); same FAIL (@WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7541","reason":"a member enters the order's  |

passes, with seconds:
plain:ioask(16) plain:seedbase(10) plain:agentatomic(135) replay:drivenname(42) plain:pacedclock(15) plain:srcstring(15) plain:idbscopejson(40) replay:seedbase(46) 
