# native fixture documents
revision: 905b398a6ac86e5b788c8785f0ac46f6fda06608
run: https://github.com/NDevTK/APIClient/actions/runs/51148517450 attempt 1

- plain PASS: 19
- plain TIMEOUT: 1
- replay PASS: 3

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | clickhash | TIMEOUT | 420 | @H ch-click-driven=1 ch-click-sink=1 ch-click-poc=0 => INCOMPLETE |

passes, with seconds:
plain:actstimer(34) plain:hostarm(58) plain:ownsplit(7) plain:orphanlist(7) plain:blankready(12) plain:candbase(138) plain:absentarm(9) plain:recordrank(172) plain:rxworker(372) replay:ownsplit(23) replay:closurekinds(26) plain:freshrun(5) plain:forkenumq(6) plain:refireclickmsg(9) plain:messaging(5) plain:closurekinds(5) plain:linktwice(8) plain:cowkeyorder(5) plain:envarm(4) plain:ownrun(23) plain:childremoverest(196) replay:linktwice(23) 
