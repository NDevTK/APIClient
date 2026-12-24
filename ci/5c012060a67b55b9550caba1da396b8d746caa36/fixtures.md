# native fixture documents
revision: 5c012060a67b55b9550caba1da396b8d746caa36
run: https://github.com/NDevTK/APIClient/actions/runs/51469630465 attempt 1

- plain PASS: 19
- plain TIMEOUT: 1
- replay PASS: 2

Nothing broken against main 14070f9d9fef39c68d01bf4d59753a8fed4f5fb4.

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | navigation | TIMEOUT | 421 | @H sandbox-fetch=0 sandbox-fetch-detached=0 hostreq=1 hostreq-fork=1 nav-open=1 nav-door=0 flow-jar=0 realm-timeline=0 flow-jar-fork=0 time-origin-deferred=1 root-jar=1 blank-pin=1 proxy-sop=0 xdoc-read=0 xdoc-job=0 iframe-nav=0 realm-reclaim=0 route-seed=0 hist-state-symbols=0 nav-state-symbols=0 => INCOMPLETE |

passes, with seconds:
plain:mrkeys(7) plain:envarm(7) plain:timegate(7) plain:envmix(7) plain:tabytes(7) plain:keydomain(8) plain:splitunits(8) plain:bodydoors(9) plain:histframe(6) plain:agentatomic(9) replay:determinism(15) plain:envbeside(11) plain:envsink(11) plain:libstate(11) plain:shuffle(11) plain:cryptoexport(12) plain:mixedroot(13) plain:keydomainwalk(13) plain:worker(8) plain:ownsplit(8) replay:mruid(25) 
