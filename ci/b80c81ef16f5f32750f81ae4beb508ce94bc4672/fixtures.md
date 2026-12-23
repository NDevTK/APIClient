# native fixture documents
revision: b80c81ef16f5f32750f81ae4beb508ce94bc4672
run: https://github.com/NDevTK/APIClient/actions/runs/51355115820 attempt 1

- plain FAIL: 1
- plain PASS: 14
- plain TIMEOUT: 1
- replay PASS: 3

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:candarrive FAIL
* plain:importchain TIMEOUT

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | candarrive | FAIL | 16 | @H ca-fired=0 ca-kept-path=0 => FAIL |
| plain | importchain | TIMEOUT | 420 | @H import-chain-depth=0 => INCOMPLETE |

passes, with seconds:
plain:closureflag(17) plain:hashpark(19) plain:fileparse-worker(20) plain:msgorigin(22) plain:sparoute(17) plain:scrollrestore(15) plain:messaging(18) replay:hashpark(29) replay:messaging(172) plain:idlunk(10) plain:fetchreply(12) plain:xhrtext(12) plain:pocaddr(12) plain:svgparseload(9) plain:clockbytes(9) plain:personwheel(9) replay:msgorigin(208) 
