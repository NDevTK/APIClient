# native fixture documents
revision: dd67dee6ecfc933b957ef6493139af9fa4399656
run: https://github.com/NDevTK/APIClient/actions/runs/51469619466 attempt 1

- plain PASS: 16
- replay FAIL: 1
- replay PASS: 5
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main 14070f9d9fef39c68d01bf4d59753a8fed4f5fb4:
* replay:callleave FAIL
* replay:refreshended UNSCORED
* replay:refreshstopped UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | callleave | FAIL | 20 | FAIL — ram OK; park OK; resume OK; same OK; slice FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL    flow_running()->cand_at_write    flow_running()->cand_write.probes","at":"engine/host/solver/decide.c:2391","r) |
| replay | refreshended | UNSCORED | 228 | UNSCORED, plain FAIL (FAIL: refresh-ended — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |
| replay | refreshstopped | UNSCORED | 33 | UNSCORED, plain FAIL (FAIL: refresh-stopped — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:scriptsrc(6) plain:replysrc(6) plain:hashsinks(8) plain:chainwrite(9) plain:rxdeval(5) plain:dynfuncsink(8) plain:msgregexp(8) plain:ttcode(6) replay:callspell(28) replay:handlerhole(32) replay:scriptsrcmodule(19) plain:replysrcbare(6) plain:scriptsrcimport(6) plain:compiledirectrest(6) plain:statesinks(8) plain:stateattack(6) plain:firecond(7) plain:reopen(8) plain:windowname(6) replay:attrtext(22) replay:metaredirect(16) 
