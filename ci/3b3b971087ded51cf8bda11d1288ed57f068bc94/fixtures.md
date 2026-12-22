# native fixture documents
revision: 3b3b971087ded51cf8bda11d1288ed57f068bc94
run: https://github.com/NDevTK/APIClient/actions/runs/51101955388 attempt 1

- plain PASS: 8
- replay FAIL: 1
- replay PASS: 5

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | fileparse-text | FAIL | 16 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2169","reason":"a candidate's delivery made the page ask `6:branch96:1:?3:===7); slice OK |

passes, with seconds:
plain:fileparse-fetch(3) plain:closurekinds(4) replay:fileparse-worker-copy(18) replay:repost(20) plain:messaging@2000(3) plain:handparam(4) replay:personresize(13) replay:handparam(21) plain:repost(2) plain:fileparse-text(3) replay:closurekinds(21) plain:fileparse-worker-copy(3) plain:uasticky(3) 
