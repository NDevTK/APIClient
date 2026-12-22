# native fixture documents
revision: 085de729c83bc1a5286bc2762e52b1bd2c0a0a79
run: https://github.com/NDevTK/APIClient/actions/runs/51105535642 attempt 1

- plain ABORT(134): 1
- plain PASS: 16
- plain TIMEOUT: 1
- replay FAIL: 1
- replay PASS: 10

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | looplen | ABORT(134) | 0 | @E {"phase":"assert","cond":"unreachable","at":"engine/host/test_forced.c:3661","reason":"`--doc looplen` names no document of this fixture; `--list-docs` prints the members"} |
| plain | requestsink | TIMEOUT | 420 | @H rq-to-found=1 rq-to-no-record=1 rq-to-fired=1 rq-go-fired-with-act=1 rq-to-left-stated=1 rq-go-left-stated=1 rq-to-assumes-none=1 rq-to-input=1 rq-go-record-same-origin=1 rq-id-marked=1 rq-other-marked=1 rq-pinned-marked=1 rq-click-marked=1 rq-forge-marked=1 rq-orphan-reached=1 rq-orphan-plain=1 rq-storage-reached=0 rq-storage-plain=1 => INCOMPLETE |
| replay | fileparse-text | FAIL | 15 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"!flow_running()    flow_running()->cand_payload == NULL","at":"engine/host/solver/decide.c:2169","reason":"a candidate's delivery made the page ask `6:branch96:1:?3:===7); slice OK |

passes, with seconds:
plain:uasticky(4) plain:closurekinds(4) plain:orphan@3000(15) replay:repost(18) replay:linktwice(143) plain:assumeloop(4) plain:handparam(4) replay:handparam(23) replay:statesinks(141) plain:fileparse-text(11) replay:closurekinds(38) replay:storedxss(312) plain:envmix(3) plain:fileparse-worker-copy(4) plain:fileparse-fetch(3) plain:recordrank(45) replay:fileparse-worker-copy(18) plain:messaging(3) plain:linktwice(5) replay:personresize(13) plain:messaging@2000(3) plain:writeloop(4) replay:personwheel(133) plain:repost(3) plain:orphan@1500(11) replay:personrelay(133) 
