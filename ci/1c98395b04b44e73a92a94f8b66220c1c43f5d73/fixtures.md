# native fixture documents
revision: 1c98395b04b44e73a92a94f8b66220c1c43f5d73
run: https://github.com/NDevTK/APIClient/actions/runs/51187419735 attempt 1

- plain PASS: 21
- replay FAIL: 1
- replay PASS: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | xdmulti | FAIL | 43 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"!act_passed(f, orphan_member_key(f->orphan_chain[k], f->orphan_chain_doc[k]))","at":"engine/host/solver/engine.c:11425","reason":"a drive takes its act at a boundary whe); park OK; resume FAIL (@WHY {"phase":"assert","cond":"!act_passed(f, orphan_member_key(f->orphan_chain[k], f->orphan_chain_doc[k]))","at":"engine/host/solver/engine.c:11425","reason":"a drive takes its act at a boundary whe); slice OK |

passes, with seconds:
plain:ownsplit(13) plain:salekeep(16) plain:clickhash(17) plain:forkenumq(17) plain:absentarm(15) plain:salefloor(14) plain:refireclickmsg(18) plain:linktwice(18) plain:seedbase(12) plain:hostarm(41) plain:leanacts(284) replay:clickhash(36) plain:onepresence(17) plain:splitunits(18) plain:sale(16) plain:recordrank(49) plain:idbkpinject(50) plain:envarm(16) plain:freshrun(16) plain:xdmulti(16) plain:ownrun(32) plain:candbase(98) replay:ownsplit(29) 
