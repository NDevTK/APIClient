# native fixture documents
revision: de260a8c458f2bc55fd9dfd5ee9d1d2bd4ebbdd0
run: https://github.com/NDevTK/APIClient/actions/runs/51439586121 attempt 1

- plain PASS: 14
- replay FAIL: 1
- replay PASS: 6

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* replay:inputmaps FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | inputmaps | FAIL | 219 | FAIL — ram unscored (timed out at 120 s); park OK; resume FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL    flow_running()->cand_at_write    flow_running()->cand_write.probes","at":"engine/host/solver/decide.c:2374","r); same FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL    flow_running()->cand_at_write    flow_running()->cand_write.probes","at":"engine/host/solver/decide.c:2374","r); slice FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL    flow_running()- |

passes, with seconds:
plain:inputpieces(11) plain:srcfragment(12) plain:msgregexp(15) plain:listraised(12) plain:routerequest(13) plain:cuthold(18) plain:inputmaps(59) replay:inputpieces(39) replay:srcfragment(45) replay:msgregexp(66) plain:firecond(6) plain:inputtests(6) plain:stateattack(6) plain:routelater(9) plain:poccarry(7) plain:routekinds(7) plain:chainwrite(9) replay:stateattack(20) replay:firecond(21) replay:inputtests(23) 
