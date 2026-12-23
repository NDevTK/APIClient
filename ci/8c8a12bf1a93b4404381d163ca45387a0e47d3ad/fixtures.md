# native fixture documents
revision: 8c8a12bf1a93b4404381d163ca45387a0e47d3ad
run: https://github.com/NDevTK/APIClient/actions/runs/51257721254 attempt 1

- plain PASS: 16
- replay FAIL: 1
- replay PASS: 5

BROKEN HERE: passes, or is not there, at main e765d34323e47360a53ffc9f13563c318ee6c29b:
* replay:parkmarks FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | parkmarks | FAIL | 260 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"tf_ram_share_arg(argc, argv) == 0    tf_doc_share(doc_name) == 0","at":"engine/host/test_forced.c:21707","reason":"`--ram-share` was given for a document whose TF_DOCS r); park OK; resume unscored (timed out at 120 s); same OK; slice unscored (timed out at 120 s) |

passes, with seconds:
plain:ioask(6) plain:seedbase(6) plain:parkmarks(9) plain:owedsale(26) plain:drivenname(5) plain:idbkpinject(25) plain:errsale(68) plain:agentatomic(112) replay:writeshapes(18) replay:drivenname(23) replay:ioask(38) plain:pacedclock(3) plain:srcstring(3) plain:salestep(9) plain:writeshapes(3) plain:checkact(5) plain:clientextent(17) plain:ceupsale(76) plain:gcsale(77) replay:seedbase(18) replay:pacedclock(48) 
