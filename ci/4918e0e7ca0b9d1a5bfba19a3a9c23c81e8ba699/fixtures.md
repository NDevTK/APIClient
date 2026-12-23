# native fixture documents
revision: 4918e0e7ca0b9d1a5bfba19a3a9c23c81e8ba699
run: https://github.com/NDevTK/APIClient/actions/runs/51361956559 attempt 1

- plain PASS: 21
- replay NOT: 1
- replay PASS: 2

Nothing broken against main 4d05e85873a41f3277d931ba923a8620026ebc9f.

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | framemoves | NOT | 15 | NOT REPLAYED — ram OK; park OK; resume unscored (not asked: no pick reached the residue); same unscored (not asked: no pick reached the residue); slice unscored (not asked: no pick reached the residue) |

passes, with seconds:
plain:framemoves(4) plain:keptanim(5) plain:keptstate(6) plain:csstransition(6) plain:personpointer(5) plain:animclock(5) plain:shadowcascade(4) plain:css(5) plain:cqunits(3) plain:tablepaint(4) plain:scrollrest(11) replay:csstransition(20) plain:framestands(6) plain:keptclass(6) plain:framepatch(7) plain:framescroll(9) plain:selectoredge(6) plain:transitionevents(7) plain:componentsite(7) plain:controlstate(6) plain:xhrtext(4) plain:gridalign(4) replay:keptclass(19) 
