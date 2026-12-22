# native fixture documents
revision: 002b9247b1f0b478b35678a57e433fcc5b0c5ea6
run: https://github.com/NDevTK/APIClient/actions/runs/51127339172 attempt 1

- plain ABORT(134): 1
- plain PASS: 15
- replay FAIL: 2
- replay PASS: 5

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | msgjson | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"queued","at":"engine/host/solver/solve.c:2516","reason":"a finding's recipe with one act left out was refused: a drive that is a later event of a body no earlier drive calls"} |
| replay | leanacts | FAIL | 222 | FAIL — ram unscored (timed out at 120 s); park OK; resume OK; slice FAIL (@WHY {"phase":"assert","cond":"queued","at":"engine/host/solver/solve.c:2516","reason":"a finding's recipe with one act left out was refused: a drive that is a later event of a body no earlier drive c) |
| replay | pacedmessage | FAIL | 136 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"!engine_below_coordinate(parent)","at":"engine/host/solver/engine.c:7717","reason":"an arm was assembled at engine.c:7281 off a replay at path work 261 below its parked ); park OK; resume unscored (timed out at 120 s); slice OK |

passes, with seconds:
plain:refirexhr(8) plain:refire(9) plain:refirereq(9) plain:pocgates(4) plain:actspress(5) plain:refireact(6) plain:leanacts(25) plain:recordrank(31) replay:repost(26) replay:linktwice(147) plain:clickhash(5) plain:refiredrive(6) plain:refireframe(10) plain:closerequest(6) plain:refireclickmsg(13) plain:flagflow(5) plain:refireopen(14) replay:personresize(17) replay:refireact(22) replay:storedxss(288) 
