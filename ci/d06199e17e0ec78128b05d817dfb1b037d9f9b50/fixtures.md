# native fixture documents
revision: d06199e17e0ec78128b05d817dfb1b037d9f9b50
run: https://github.com/NDevTK/APIClient/actions/runs/51461414647 attempt 1

- plain PASS: 4
- replay NOT: 1
- replay PASS: 19

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* replay:agentatomic NOT

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | agentatomic | NOT | 534 | NOT REPLAYED — ram unscored (timed out at 120 s); park OK; resume unscored (timed out at 120 s); same unscored (timed out at 120 s); slice unscored (timed out at 120 s) |

passes, with seconds:
plain:gridlisting(3) plain:cqunits(4) replay:subgrid(34) replay:candslot(26) replay:messaging(238) replay:refirexhr(189) replay:webfont(260) replay:worker(36) replay:storedread(25) replay:wirebody(57) replay:cuthold(194) plain:flowhints(14) plain:ioclip(66) replay:msghost(51) replay:candarrive(58) replay:ownrun(116) replay:reopen(56) replay:declwake(64) replay:msgorigin(213) replay:orphan(169) replay:linkfork(254) replay:arrstoresale(50) replay:idbscopejson(259) 
