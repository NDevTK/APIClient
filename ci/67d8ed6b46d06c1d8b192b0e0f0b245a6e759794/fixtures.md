# native fixture documents
revision: 67d8ed6b46d06c1d8b192b0e0f0b245a6e759794
run: https://github.com/NDevTK/APIClient/actions/runs/51467413048 attempt 1

- plain PASS: 17
- replay FAIL: 1
- replay PASS: 5
- NO ROW: 1

BROKEN HERE: passes, or is not there, at main 14070f9d9fef39c68d01bf4d59753a8fed4f5fb4:
* replay:callleave FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | callleave | FAIL | 30 | FAIL — ram OK; park OK; resume OK; same OK; slice FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL    flow_running()->cand_at_write    flow_running()->cand_write.probes","at":"engine/host/solver/decide.c:2391","r) |
| replay | refreshended | NO ROW | | |

passes, with seconds:
plain:dynfuncsink(11) plain:hashsinks(12) plain:msgregexp(12) plain:chainwrite(12) plain:rxdeval(10) plain:windowname(10) plain:indexgate(10) plain:storednamed(11) plain:pathrequest(6) replay:callspell(31) replay:handlerhole(39) replay:metarefresh(158) plain:firecond(10) plain:compiledirectrest(10) plain:reopen(10) plain:statesinks(12) plain:metaredirect(9) plain:hashpark(11) plain:stateattack(12) plain:ttcode(12) replay:attrtext(32) replay:refreshstated(193) 
