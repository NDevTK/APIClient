# native fixture documents
revision: d91c7f0e32541e795386584b75895eb5032fdb54
run: https://github.com/NDevTK/APIClient/actions/runs/51346846918 attempt 1

- plain PASS: 11
- plain TIMEOUT: 1
- replay PASS: 10

Nothing broken against main 4634ddba99fae6ffb8d27e095a93d47ba09037c4.

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | navigation | TIMEOUT | 420 | @H sandbox-fetch=0 sandbox-fetch-detached=0 hostreq=1 hostreq-fork=1 nav-open=1 nav-door=0 flow-jar=0 realm-timeline=0 flow-jar-fork=0 time-origin-deferred=1 root-jar=1 blank-pin=1 proxy-sop=0 xdoc-read=0 xdoc-job=0 iframe-nav=0 realm-reclaim=0 route-seed=0 hist-state-symbols=0 nav-state-symbols=0 => INCOMPLETE |

passes, with seconds:
plain:declwake(6) plain:idbkpinject(6) plain:deferstarve(43) plain:cutshed(39) plain:gcsale(108) replay:declwake(32) replay:worker(40) replay:reopen(30) replay:idbkpinject(161) replay:deferstarve(257) plain:linkrest(17) plain:messaging(19) plain:parkmarks(24) plain:realmsell(33) plain:linkfork(75) plain:ceupsale(133) replay:linkrest(47) replay:messaging(181) replay:linkfork(283) replay:msghost(363) replay:cuthold(260) 
