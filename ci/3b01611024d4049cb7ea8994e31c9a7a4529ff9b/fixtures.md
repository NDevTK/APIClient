# native fixture documents
revision: 3b01611024d4049cb7ea8994e31c9a7a4529ff9b
run: https://github.com/NDevTK/APIClient/actions/runs/51343000660 attempt 1

- plain FAIL: 3
- plain PASS: 15
- plain TIMEOUT: 3
- replay FAIL: 1
- replay PASS: 2

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:hashpark FAIL
* plain:pocaddr FAIL
* plain:sparoute TIMEOUT
* plain:svgparseload FAIL
* replay:refirexhr FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | candbase | TIMEOUT | 420 | @H cbase-fired=0 => INCOMPLETE |
| plain | candstarve | TIMEOUT | 421 | @H fst-fired=0 => INCOMPLETE |
| plain | hashpark | FAIL | 4 | @H s-park=1 s-park-delivprobe=1 s-park-delivran=1 s-park-delivmeas=1 s-park-nodeliver=1 s-park-ran=1 s-park-runway=1 s-park-substituted=1 s-park-sinkstrings=1 s-park-witnessed=1 s-park-ownwrites=1 s-other-fired=0 s-park-keptdeliverable=1 s-park-noescape=1 => FAIL |
| plain | pocaddr | FAIL | 6 | @H pa-ref-fired=1 pa-ref-attack=1 pa-name-fired=1 pa-name-attack=1 pa-hash-fired=1 pa-hash-attack=1 pa-hash-navigation=1 pa-query-fired=1 pa-query-attack=0 => FAIL |
| plain | sparoute | TIMEOUT | 420 | @H sr-route=1 sr-chunk=1 sr-handler=1 sr-sink=1 sr-poc=0 => INCOMPLETE |
| plain | svgparseload | FAIL | 4 | @H spl-order=1 spl-detached-fired=0 => FAIL |
| replay | refirexhr | FAIL | 38 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"f->started == (path != NULL) && !f->paged","at":"engine/host/solver/engine.c:19528","reason":"an unwritten stub's recorded path and its start mark disagree, or its recip); park OK; resume OK; same OK; slice OK |

passes, with seconds:
plain:candslot(7) plain:flagflow(7) plain:refirexhr(11) plain:cutboot(12) plain:msgimgload(7) plain:refireclickmsg(9) plain:swapfn(6) plain:refireframe(11) plain:tuplegate(4) replay:pathsrc(15) plain:determinism(4) plain:poccarry(4) plain:msglang(5) plain:seedbase(6) plain:refiredrive(8) plain:ttsink(4) replay:stateattack(17) 
