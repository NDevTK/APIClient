# native fixture documents
revision: 6c707cad6e977538d92e35989ec4d0bfc046f828
run: https://github.com/NDevTK/APIClient/actions/runs/51451927081 attempt 1

- plain PASS: 12
- replay NOT: 1

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* replay:undokeys NOT

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | undokeys | NOT | 45 | NOT REPLAYED — ram OK; park OK; resume unscored (not asked: no pick reached the residue); same unscored (not asked: no pick reached the residue); slice unscored (not asked: no pick reached the residue) |

passes, with seconds:
plain:keptwrite(19) plain:childkept(21) plain:primarykeys(22) plain:undokeys(25) plain:sheettransition(14) plain:personact(12) plain:keptread(6) plain:childunseen(6) plain:keptcontain(6) plain:richkeys(8) plain:persontype(5) plain:repaint(6) 
