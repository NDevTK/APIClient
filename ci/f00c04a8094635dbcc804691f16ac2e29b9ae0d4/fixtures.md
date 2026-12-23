# native fixture documents
revision: f00c04a8094635dbcc804691f16ac2e29b9ae0d4
run: https://github.com/NDevTK/APIClient/actions/runs/51292599345 attempt 1

- plain PASS: 4
- replay PASS: 3

Nothing broken against main bca65e00e42411acc5de886368f0216e5f7a0876.

| mode | document | verdict | s | why |
|---|---|---|---|---|

passes, with seconds:
plain:personslow(3) plain:personrelay(3) replay:personslowrelay(19) replay:refireact(28) plain:personslowrelay(2) plain:refireact(4) replay:personrelay(19) 
