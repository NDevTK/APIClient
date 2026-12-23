# native fixture documents
revision: 0928b47b62ec46b29e6239c87ebe0a0398190aab
run: https://github.com/NDevTK/APIClient/actions/runs/51259513641 attempt 1

- plain ABORT(134): 1
- plain PASS: 12
- replay NOT: 1
- replay PASS: 7

BROKEN HERE: passes, or is not there, at main 8f9d6250c35e035a9164ce9728ad1a70a955a3e3:
* plain:agentatomic ABORT(134)
* replay:idbscopejson NOT

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | agentatomic | ABORT(134) | 70 | @WHY {"phase":"assert","cond":"forked    f->born_ask_slot == 0    decide_cursor() != f->born_ask_slot    !flow_in_prefix(f)    engine_clock_coord() == f->born_ask","at":"engine/host/solver/engine.c:7812","reason":"a replay stood at slot 18, where its member was forked, at path work 6945366 where the parent asked it at 6945331 (recorded coordinate 7215349) — a step before the decision ran or charged what the parent's path did not"} |
| replay | idbscopejson | NOT | 524 | NOT REPLAYED — ram unscored (timed out at 120 s); park OK; resume unscored (timed out at 120 s); same unscored (timed out at 120 s); slice unscored (timed out at 120 s) |

passes, with seconds:
plain:drivenname(4) plain:pacedclock(4) plain:parkmarks(8) plain:salestep(10) plain:refireclickmsg(10) plain:gentext(7) plain:errsale(45) replay:drivenname(18) replay:writeshapes(18) replay:ioask(32) replay:refireclickmsg(28) plain:seedbase(6) plain:ioask(6) plain:checkact(5) plain:owedsale(20) plain:candbase(191) replay:seedbase(16) replay:checkact(39) replay:pacedclock(45) 
