# native fixture documents
revision: dffd8b012631b861468e96254c4cb6d8ec5a4e7e
run: https://github.com/NDevTK/APIClient/actions/runs/51449228482 attempt 1

- plain PASS: 14
- replay FAIL: 1
- replay PASS: 6

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* replay:inputmaps FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | inputmaps | FAIL | 21 | FAIL — ram FAIL (FAIL: imA-table — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic); park OK; resume FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL    flow_running()->cand_at_write    flow_running()->cand_write.probes","at":"engine/host/solver/decide.c:2391","r); same FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL    flow_running()->cand_at_write    flow_running()->cand_write.probes","at":"en |

passes, with seconds:
plain:firecond(7) plain:inputmaps(7) plain:stateattack(8) plain:inputtests(8) plain:routekinds(6) plain:routelater(8) plain:cuthold(10) replay:inputtests(20) replay:firecond(23) replay:msgregexp(38) plain:inputpieces(4) plain:inputreverse(5) plain:srcfragment(6) plain:msgregexp(8) plain:routerequest(4) plain:listraised(5) plain:poccarry(4) replay:stateattack(21) replay:inputpieces(21) replay:inputreverse(48) 
