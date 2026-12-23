# native fixture documents
revision: a0eee551fb9ed10e9e7350557e0018639a20f677
run: https://github.com/NDevTK/APIClient/actions/runs/51403734343 attempt 1

- plain PASS: 12
- replay NOT: 1
- replay PASS: 11

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* replay:msgorigin NOT

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | msgorigin | NOT | 422 | NOT REPLAYED — ram OK; park OK; resume unscored (timed out at 120 s); same unscored (timed out at 120 s); slice unscored (timed out at 120 s) |

passes, with seconds:
plain:taindex(5) plain:arrstore(5) plain:tabytes(5) plain:wirebody(5) plain:bodyread(2) plain:spaniso(3) replay:cowkeyordersale(17) replay:pacedmessage(27) replay:bodyread(18) replay:wirebody(65) replay:arrstore(22) replay:requestunk(90) plain:clockbytes(6) plain:tasetunk(6) plain:arrstoresale(6) plain:tacount(6) plain:fetchreply(4) plain:pacedmessage(4) replay:arrstoresale(25) replay:spaniso(26) replay:tabytes(23) replay:candslot(25) replay:fetchreply(27) 
