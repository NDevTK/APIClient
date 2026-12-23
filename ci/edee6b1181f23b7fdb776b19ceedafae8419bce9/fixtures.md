# native fixture documents
revision: edee6b1181f23b7fdb776b19ceedafae8419bce9
run: https://github.com/NDevTK/APIClient/actions/runs/51318755218 attempt 1

- plain PASS: 12
- replay PASS: 2

Nothing broken against main 4634ddba99fae6ffb8d27e095a93d47ba09037c4.

| mode | document | verdict | s | why |
|---|---|---|---|---|

passes, with seconds:
plain:stateattack(6) plain:storednamed(6) plain:storednote(7) plain:storedxss(7) plain:storedidb(4) plain:firecond(4) replay:storednamed(25) plain:storedread(5) plain:storedtoken(5) plain:storedreq(6) plain:statesinks(7) plain:pocgates(4) plain:absentarm(4) replay:storedread(17) 
