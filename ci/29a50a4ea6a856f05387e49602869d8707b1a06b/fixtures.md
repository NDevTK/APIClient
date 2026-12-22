# native fixture documents
revision: 29a50a4ea6a856f05387e49602869d8707b1a06b
run: https://github.com/NDevTK/APIClient/actions/runs/51195757226 attempt 1

- plain PASS: 20
- plain TIMEOUT: 1
- replay NOT: 1
- replay PASS: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | msgimgload | TIMEOUT | 420 | @H mi-load-first=1 mi-load-own-task=1 mi-msg-first=1 mi-sink=1 mi-poc=1 mi2-load-first=1 mi2-load-own-task=1 mi2-msg-first=1 mi2-sink=1 mi2-poc=1 mi3-load-first=1 mi3-load-own-task=1 mi3-msg-first=0 mi3-sink=0 mi3-poc=0 mi3-preview-arm=1 mi3-poc-pinned=0 => INCOMPLETE |
| replay | sightways | NOT | 399 | NOT REPLAYED — ram unscored (timed out at 120 s); park OK; resume unscored (timed out at 120 s); slice unscored (timed out at 120 s) |

passes, with seconds:
plain:requestpieces(9) plain:flagflow(11) plain:assumeloop(12) plain:sightings(16) plain:actsdispatch(10) plain:actspress(10) plain:witnessclass(11) plain:recordkind(12) plain:orphan(71) plain:requestsink(163) replay:sightings(33) plain:symname(6) plain:requestunk(6) plain:libstate(4) plain:clobber(11) plain:actskey(5) plain:popbutton(6) plain:witdepth(6) plain:requestdoors(3) plain:actstimer(11) plain:sightways(31) 
