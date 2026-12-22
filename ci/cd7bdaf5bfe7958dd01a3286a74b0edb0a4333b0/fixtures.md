# native fixture documents
revision: cd7bdaf5bfe7958dd01a3286a74b0edb0a4333b0
run: https://github.com/NDevTK/APIClient/actions/runs/51200241344 attempt 1

- plain PASS: 21
- replay FAIL: 1
- replay PASS: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | sale | FAIL | 101 | FAIL — ram FAIL (FAIL: sale-restored-credited sale-spill-returns sale-forced-returns — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream ab); park OK; resume FAIL (FAIL: resumed-doc (refused 0, armed 5, met 4, left 0, moment 0) — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above ); slice OK |

passes, with seconds:
plain:salefind(7) plain:strdom(8) plain:salecell(10) plain:saledispatch(7) plain:sale(10) plain:slotkeys(5) plain:saleroot(20) plain:msgchain(11) plain:orphanlist(6) plain:ownrun(21) plain:candbase(186) replay:orphanlist(137) plain:compilejoin(7) plain:saleapply(8) plain:salector(9) plain:saleswap(13) plain:salepexec(8) plain:salekeep(9) plain:refireclickmsg(11) plain:msgimgload(20) plain:idbkpinject(26) plain:leanacts(118) replay:msgchain(33) 
