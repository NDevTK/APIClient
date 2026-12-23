# native fixture documents
revision: 0322c413d9930fb581722efb7f88fff865f1f4a6
run: https://github.com/NDevTK/APIClient/actions/runs/51392770001 attempt 1

- plain PASS: 13
- replay NOT: 3

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* replay:framescroll NOT
* replay:personscroll NOT
* replay:scrollahead NOT

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | framescroll | NOT | 19 | NOT REPLAYED — ram OK; park OK; resume unscored (not asked: no pick reached the residue); same unscored (not asked: no pick reached the residue); slice unscored (not asked: no pick reached the residue) |
| replay | personscroll | NOT | 14 | NOT REPLAYED — ram OK; park OK; resume unscored (not asked: no pick reached the residue); same unscored (not asked: no pick reached the residue); slice unscored (not asked: no pick reached the residue) |
| replay | scrollahead | NOT | 16 | NOT REPLAYED — ram OK; park OK; resume unscored (not asked: no pick reached the residue); same unscored (not asked: no pick reached the residue); slice unscored (not asked: no pick reached the residue) |

passes, with seconds:
plain:framemoves(5) plain:scrollahead(7) plain:framepatch(7) plain:repaint(8) plain:fixedscroll(6) plain:personscroll(5) plain:paintrest(5) plain:framestands(4) plain:keptstep(5) plain:overflowclip(5) plain:framescroll(6) plain:scrollbars(4) plain:bgimage(5) 
