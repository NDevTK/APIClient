# native fixture documents
revision: 8f434a0c5c9106dccd16ae83991bb84b0014e346
run: https://github.com/NDevTK/APIClient/actions/runs/51249262977 attempt 1

- plain PASS: 19
- replay FAIL: 1
- replay PASS: 4

BROKEN HERE: passes, or is not there, at main 63d2429edaa4bb3c5cdcfe096efe2d7749ca76eb:
* replay:rafcancel FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | rafcancel | FAIL | 37 | FAIL — ram OK; park OK; resume FAIL (https://x.test/api/rafcancel?ran=1 was asked for as derived unpinned driven, milder than the uninterrupted run ever asked); same OK; slice OK |

passes, with seconds:
plain:frameorder(16) plain:deferframe(16) plain:pacedclock(18) plain:framerace(13) plain:timers(14) plain:orphantimer(16) plain:framestarve(57) plain:ownrun(43) plain:pacedmessage(17) plain:actstimer(117) replay:timers(52) replay:framestarve(310) plain:rafcancel(5) plain:dwspin(6) plain:framepaint(9) plain:scriptload(5) plain:replytimer(7) plain:ioask(12) plain:getanims(5) plain:deferstarve(28) plain:races(24) replay:deferframe(19) replay:dwspin(94) 
