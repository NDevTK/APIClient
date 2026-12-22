# native fixture documents
revision: d205460ef2e5c2a593d918be0ba34c63dda49a09
run: https://github.com/NDevTK/APIClient/actions/runs/51140739377 attempt 1

- plain FAIL: 1
- plain PASS: 10
- replay FAIL: 1
- replay NOT: 1
- replay PASS: 7

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | quotes | FAIL | 28 | @H quote-depth=0 quote-auto=0 quote-ua=1 style-containment-scope=0 => FAIL |
| replay | leanacts | FAIL | 503 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"f->pc.stand_digest == f->resume_pc.stand_digest","at":"engine/host/solver/flow.c:2631","reason":"a member the cold tier rebuilt (replayed) reached its parked stand serie); park OK; resume unscored (timed out at 120 s); slice unscored (timed out at 120 s) |
| replay | storedxss | NOT | 394 | NOT REPLAYED — ram unscored (timed out at 120 s); park OK; resume unscored (timed out at 120 s); slice unscored (timed out at 120 s) |

passes, with seconds:
plain:messaging(13) plain:msgjson(16) plain:refireact(20) plain:candslot(12) plain:flexfloat(10) plain:leanacts(100) replay:personresize(35) replay:handparam(54) replay:fileparse-text(48) plain:clickhash(5) plain:refire(10) plain:blankready(11) plain:orphan@3000(88) replay:repost(26) replay:refireact(34) replay:closurekinds(146) replay:personrelay(139) 
