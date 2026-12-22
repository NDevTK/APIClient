# native fixture documents
revision: 70a0939a7466316c4d14892d7ec79bdaf7ff1e02
run: https://github.com/NDevTK/APIClient/actions/runs/51185540614 attempt 1

- plain PASS: 18
- replay FAIL: 1
- replay PASS: 3

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | requestunk | FAIL | 28 | FAIL — ram OK; park OK; resume FAIL (@WHY {"phase":"assert","cond":"g_c == dec_total()","at":"engine/host/solver/decide.c:1594","reason":"the held arrival (a reply arrives) landed at slot 10 of a record of 11 slot(s) that does not take i); slice OK |

passes, with seconds:
plain:srcmember(6) plain:srcmessage(7) plain:requestunk(8) plain:tuplegate(4) plain:srcstring(13) plain:msgjson(6) plain:strdom(8) plain:dateslot(3) plain:replytimer(7) replay:replyrec(13) replay:tuplegate(13) plain:srccontainer(7) plain:regexfacet(7) plain:srcfragment(8) plain:uasticky(8) plain:pocgates(7) plain:rxsearch(7) plain:candbase(11) plain:refire(7) plain:replywake(17) replay:dateslot(18) 
