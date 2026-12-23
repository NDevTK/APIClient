# native fixture documents
revision: 5075c745e2e0d05d67f230fde076f223d3eb913e
run: https://github.com/NDevTK/APIClient/actions/runs/51290926100 attempt 1

- plain FAIL: 1
- plain PASS: 9
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* plain:gridtight FAIL
* replay:gridtight UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | gridtight | FAIL | 15 | @H gridtight-0=0 gridtight-1=0 gridtight-2=0 gridtight-3=0 gridtight-4=1 gridtight-5=0 gridtight-6=0 gridtight-t0=0 gridtight-t1=0 => FAIL |
| replay | gridtight | UNSCORED | 30 | UNSCORED, plain FAIL (FAIL: gridtight-0 gridtight-1 gridtight-2 gridtight-3 gridtight-5 gridtight-6 gridtight-t0 gridtight-t1 — that is the whole of what this run left unanswered; each named row states its own claim where ) |

passes, with seconds:
plain:gridnest4(14) plain:gridrun(15) plain:gridsizing(16) plain:gridalign(9) plain:gridtemplate(5) plain:gridnest2(6) plain:griditem(6) plain:gridnest8(6) plain:gridreplaced(4) 
