# native fixture documents
revision: 4e5257dbfad7101ad6b657ef96c8c137558742f3
run: https://github.com/NDevTK/APIClient/actions/runs/51471799961 attempt 1

- plain ABORT(134): 1
- plain PASS: 9

BROKEN HERE: passes, or is not there, at main 14070f9d9fef39c68d01bf4d59753a8fed4f5fb4:
* plain:deepnest ABORT(134)

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | deepnest | ABORT(134) | 6 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/solver/rest_unit.c:210","reason":"one rest unit of kind 5 (13500 items) retired 54108 units of work — a whole cooperative quantum is 54000, and the entire argument for resting at a chosen granularity rather than at the substrate's finest item is that a coarser unit DELAYS a due suspension by at most one unit's work, which is acceptable only while that work is small against the slice the scheduler already lets a flow hold. At this size it is not: a higher-value sibling that became runnable at the start of this unit waited longer th |

passes, with seconds:
plain:percentheight(9) plain:keptwrite(13) plain:rootcontainer(13) plain:cssclip(13) plain:gridlisting(7) plain:percentpeer(6) plain:flexpctratio(6) plain:floatheld(6) plain:keptbox(8) 
