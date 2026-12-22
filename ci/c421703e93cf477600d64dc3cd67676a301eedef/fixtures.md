# native fixture documents
revision: c421703e93cf477600d64dc3cd67676a301eedef
run: https://github.com/NDevTK/APIClient/actions/runs/50973621669 attempt 1

- plain ABORT(134): 2
- plain PASS: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | arrivalexit | ABORT(134) | 10 | @WHY {"phase":"assert","cond":"held == 0    held == entry    pend_due_with(reg, i, 0, 0) <= held_due","at":"engine/host/solver/pending.c:785","reason":"entry 4's arrival was placed by 10003689 while entry 3's bound by 5003719 stands unlanded — the race asks about the earliest arrival, and a bound is the next reply-clock unit, which nothing precedes"} |
| plain | orphan | ABORT(134) | 62 | @H orphan=1 orphan-gate=1 orphan-loop=1 orphan-ident=1 orphan-ccode=1 orphan-update=1 orphan-clamp=1 orphan-date1=1 orphan-datef=1 orphan-sib-ran=1 orphan-sib-other=0 orphan-sib-refused=1 => INCOMPLETE |

passes, with seconds:
plain:foldsite(11) 
