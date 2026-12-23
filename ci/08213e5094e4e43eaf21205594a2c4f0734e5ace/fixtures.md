# native fixture documents
revision: 08213e5094e4e43eaf21205594a2c4f0734e5ace
run: https://github.com/NDevTK/APIClient/actions/runs/51300496113 attempt 1

- plain FAIL: 2
- plain PASS: 10
- replay FAIL: 1
- replay PASS: 8

BROKEN HERE: passes, or is not there, at main d2c3e9176417b75a1d63ca6823cf61d72ca048b5:
* replay:cqsheetrest FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | framestands | FAIL | 4 | @H frame-stands=0 => FAIL |
| plain | numberform | FAIL | 3 | @H number-form=1 layout-unit-length=0 => FAIL |
| replay | cqsheetrest | FAIL | 23 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"pending_get_int(e, PEND_DUE) == reply_trail_due(reply_trail_row_of(f->trail, pending_get_int(e, PEND_SLOT)))","at":"engine/host/solver/engine.c:1015","reason":"a replay ); park OK; resume OK; same OK; slice OK |

passes, with seconds:
plain:personresize(4) plain:cssshadow(5) plain:layoutshed(6) plain:flextable(5) plain:hiddenpaint(19) replay:keptstate(36) replay:transitionevents(40) replay:observerrest(80) replay:innertext(17) replay:scrollrest(509) plain:controlpaint(6) plain:cqdrive(6) plain:slotrest(6) plain:scrollarea(7) plain:resizerender(3) replay:csstransition(20) replay:clientextent(85) replay:layoutshed(137) 
