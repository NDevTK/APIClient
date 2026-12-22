# native fixture documents
revision: 3b3b971087ded51cf8bda11d1288ed57f068bc94
run: https://github.com/NDevTK/APIClient/actions/runs/51101968330 attempt 1

- plain PASS: 5
- plain TIMEOUT: 1
- replay FAIL: 1
- replay PASS: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | requestsink | TIMEOUT | 420 | @H rq-to-found=1 rq-to-no-record=1 rq-to-fired=1 rq-go-fired-with-act=1 rq-to-left-stated=1 rq-go-left-stated=1 rq-to-assumes-none=1 rq-to-input=1 rq-go-record-same-origin=1 rq-id-marked=1 rq-other-marked=1 rq-pinned-marked=1 rq-click-marked=1 rq-forge-marked=1 rq-orphan-reached=1 rq-orphan-plain=1 rq-storage-reached=0 rq-storage-plain=1 => INCOMPLETE |
| replay | linktwice | FAIL | 130 | FAIL — ram OK; park OK; resume FAIL (exit null); slice OK |

passes, with seconds:
plain:assumeloop(4) plain:recordrank(31) plain:linktwice(8) replay:statesinks(151) plain:envmix(3) plain:writeloop(5) replay:storedxss(300) 
