# native fixture documents
revision: 9e0a3e130179c6be52cabfae460e17dce1dae2c0
run: https://github.com/NDevTK/APIClient/actions/runs/51131335463 attempt 1

- plain ABORT(134): 1
- plain PASS: 6
- plain TIMEOUT: 1
- replay PASS: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | agentatomic | TIMEOUT | 420 | @H agent-atomic-arms=0 => INCOMPLETE |
| plain | cspworker | ABORT(134) | 4 | @E {"phase":"assert","cond":"d != NULL","at":"engine/host/browser/core/dom/document.c:277","reason":"engine/host/browser/core/dom/document.c:4311 asked a realm WHICH DOCUMENT it is in a realm that has none. TWO KINDS REACH HERE and this message used to name one. A WorkerGlobalScope realm is the first: core/realm.h's per-REALM column builds it and places every `[Exposed]` member on it. The second is the FIRST REALM OF AN AGENT A HOST BROUGHT UP WITH NO NAVIGABLE, which core/platform.c states is a `Window` realm and which has no Document either. Neither goes through document_install, so this rea |

passes, with seconds:
plain:framenav(15) plain:recordkind(16) plain:fetchreply(17) replay:recordkind(56) plain:operation(4) plain:jsframe(4) plain:histframe(5) 
