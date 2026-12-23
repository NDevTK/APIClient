# native fixture documents
revision: a409d3ec442642e4029f6a66351d7d51e09e2056
run: https://github.com/NDevTK/APIClient/actions/runs/51251884033 attempt 1

- plain PASS: 14
- plain TIMEOUT: 1
- replay FAIL: 2
- replay PASS: 4

BROKEN HERE: passes, or is not there, at main 6d4153c13068297a488788e9d582840e1710b844:
* plain:ceupsale TIMEOUT
* replay:ioask FAIL
* replay:pacedclock FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | ceupsale | TIMEOUT | 420 | @H ce-upgrade-sale=0 => INCOMPLETE |
| replay | ioask | FAIL | 116 | FAIL — ram OK; park OK; resume FAIL (https://x.test/api/ioask-threshold-other was asked for as derived unpinned driven, milder than the uninterrupted run asked in 16 times its 1001 events); same FAIL (https://x.test/api/ioask-threshold-other was asked for as derived unpinned driven, milder than the uninterrupted run asked in 16 times its 1001 events); slice OK |
| replay | pacedclock | FAIL | 47 | FAIL — ram OK; park OK; resume FAIL (https://x.test/api/pc-fork?at=7000 was asked for as derived unpinned undriven, milder than the uninterrupted run asked in 16 times its 1106 events); same OK; slice OK |

passes, with seconds:
plain:checkact(8) plain:srcstring(9) plain:seedbase(9) plain:groupedreplaced(9) plain:drivenname(10) plain:agentatomic(179) plain:candbase(328) replay:writeshapes(28) replay:drivenname(29) plain:writeshapes(7) plain:srcreach(8) plain:driverow(4) plain:scriptload(5) plain:idbscopejson(30) plain:gentext(59) plain:errsale(176) replay:seedbase(19) replay:writeshapesdom(102) 
