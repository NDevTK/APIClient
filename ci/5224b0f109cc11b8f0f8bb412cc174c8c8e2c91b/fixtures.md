# native fixture documents
revision: 5224b0f109cc11b8f0f8bb412cc174c8c8e2c91b
run: https://github.com/NDevTK/APIClient/actions/runs/51101581983 attempt 1

- plain FAIL: 1
- plain PASS: 21
- plain TIMEOUT: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | agentatomic | TIMEOUT | 420 | @H agent-atomic-arms=0 => INCOMPLETE |
| plain | bgimage | FAIL | 42 | @H background-image-paint=1 background-image-computed=1 background-image-fetch=0 => FAIL |

passes, with seconds:
plain:compilelabelrest(6) plain:canvas2d(6) plain:codepoint(6) plain:absentarm(7) plain:compilelookstrrest(5) plain:compilearrayrest(5) plain:actspress(5) plain:canvasimg(5) plain:compileasyncrest(7) plain:compileparenrest(8) plain:checkact(8) plain:compilererest(6) plain:checkclick(6) plain:compiledirectrest(6) plain:attrpres(9) plain:compilejoin(13) plain:compilestrrest(15) plain:clientextent(19) plain:clonehandler(8) plain:compilejoinclassic(11) plain:buttonlayout(12) 
