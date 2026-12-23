# native fixture documents
revision: 720aac1d9335094b9bec5488b825dc81fb94a85b
run: https://github.com/NDevTK/APIClient/actions/runs/51255784523 attempt 1

- plain ABORT(134): 5
- plain PASS: 11
- replay PASS: 2
- replay UNSCORED: 1
- NO ROW: 3

BROKEN HERE: passes, or is not there, at main e765d34323e47360a53ffc9f13563c318ee6c29b:
* plain:ceupsale ABORT(134)
* plain:errsale ABORT(134)
* plain:gcsale ABORT(134)
* plain:owedsale ABORT(134)
* plain:parkmarks ABORT(134)
* replay:parkmarks UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | ceupsale | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| plain | errsale | ABORT(134) | 15 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| plain | gcsale | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| plain | owedsale | ABORT(134) | 13 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| plain | parkmarks | ABORT(134) | 13 | @WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact flow_observed_class reads did not report it (flow_observed_class_moved)"} |
| replay | parkmarks | UNSCORED | 18 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"st->share == flow_share_of(f)","at":"engine/host/solver/flow.c:7554","reason":"a member enters the order's index standing in the other share's class — a writer of a fact) |
| replay | drivenname | NO ROW | | |
| replay | ioask | NO ROW | | |
| replay | writeshapes | NO ROW | | |

passes, with seconds:
plain:ioask(17) plain:seedbase(13) plain:drivenname(12) plain:idbkpinject(33) plain:agentatomic(120) plain:srcstring(6) plain:pacedclock(6) plain:writeshapes(4) plain:checkact(5) plain:salestep(10) plain:clientextent(16) replay:seedbase(23) replay:pacedclock(55) 
