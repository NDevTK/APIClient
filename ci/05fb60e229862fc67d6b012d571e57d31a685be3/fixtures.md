# native fixture documents
revision: 05fb60e229862fc67d6b012d571e57d31a685be3
run: https://github.com/NDevTK/APIClient/actions/runs/51246647789 attempt 1

- plain PASS: 15
- replay PASS: 3

Nothing broken against main 63d2429edaa4bb3c5cdcfe096efe2d7749ca76eb.

| mode | document | verdict | s | why |
|---|---|---|---|---|

passes, with seconds:
plain:nomodule(5) plain:scriptload(5) plain:modload(6) plain:loaddelay(5) plain:imgpending(5) plain:rafcancel(7) plain:importmap(5) plain:deferstarve(26) replay:scriptload(18) replay:deferstarve(104) plain:dwload(13) plain:deferframe(14) plain:sheetblock(14) plain:scripterr(14) plain:frameorder(13) plain:framepaint(17) plain:ownrun(27) replay:deferframe(36) 
