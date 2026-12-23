# native fixture documents
revision: 9ac3c0da5fb5f8bb86bb070446f7e31287d5edbd
run: https://github.com/NDevTK/APIClient/actions/runs/51256741421 attempt 1

- plain ABORT(134): 5
- plain PASS: 11
- replay FAIL: 2
- replay PASS: 3
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main e765d34323e47360a53ffc9f13563c318ee6c29b:
* plain:ceupsale ABORT(134)
* plain:errsale ABORT(134)
* plain:gcsale ABORT(134)
* plain:owedsale ABORT(134)
* plain:parkmarks ABORT(134)
* replay:ioask FAIL
* replay:parkmarks UNSCORED
* replay:writeshapes FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | ceupsale | ABORT(134) | 3 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| plain | errsale | ABORT(134) | 3 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| plain | gcsale | ABORT(134) | 3 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| plain | owedsale | ABORT(134) | 3 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| plain | parkmarks | ABORT(134) | 3 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| replay | ioask | FAIL | 31 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact); park OK; resume OK; same OK; slice OK |
| replay | parkmarks | UNSCORED | 14 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact) |
| replay | writeshapes | FAIL | 15 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact); park OK; resume FAIL (@WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact); same FAIL (@WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's  |

passes, with seconds:
plain:ioask(4) plain:seedbase(3) plain:drivenname(4) plain:idbkpinject(20) plain:agentatomic(75) replay:drivenname(18) plain:srcstring(4) plain:pacedclock(4) plain:writeshapes(3) plain:checkact(4) plain:salestep(7) plain:clientextent(11) replay:seedbase(18) replay:pacedclock(48) 
