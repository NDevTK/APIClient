# native fixture documents
revision: 357251d03bfebee9938fa37ae348d4b5be8b00e0
run: https://github.com/NDevTK/APIClient/actions/runs/51282776066 attempt 1

- plain PASS: 10
- plain TIMEOUT: 1

Nothing broken against main bca65e00e42411acc5de886368f0216e5f7a0876.

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | candbase | TIMEOUT | 421 | @H cbase-fired=0 => INCOMPLETE |

passes, with seconds:
plain:msghost(6) plain:msglang(6) plain:hostappend(7) plain:agentcompile(9) plain:deferstarve(18) plain:chainsale(343) plain:msgregexp(4) plain:msglist(4) plain:messaging(5) plain:cuthold(9) 
