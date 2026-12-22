# native fixture documents
revision: 1643d5a2d158366e46feb482492e76b97983da6e
run: https://github.com/NDevTK/APIClient/actions/runs/51182277536 attempt 1

- plain ABORT(134): 1
- plain PASS: 21
- replay PASS: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | requestunk | ABORT(134) | 4 | @WHY {"phase":"assert","cond":"!f->cand_head && vfk < 0","at":"engine/host/solver/solve.c:4852","reason":"a candidate composed a head over the one it was seeded with"} |

passes, with seconds:
plain:rxprefix(5) plain:candslot(5) plain:rxsearch(5) plain:regexfacet(6) plain:indexgate(6) plain:tworoot(6) plain:pocgates(7) plain:msgjson(6) plain:sparoute(5) plain:refire(6) replay:regexfacet(15) plain:strsearch(5) plain:rxtest(5) plain:tuplegate(6) plain:strdom(7) plain:lochashpath(5) plain:poccarry(7) plain:joincompose(7) plain:witnessclass(7) plain:affixgate(7) plain:candbase(13) plain:srcreach(83) replay:tuplegate(19) 
