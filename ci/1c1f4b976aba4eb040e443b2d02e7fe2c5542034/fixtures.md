# native fixture documents
revision: 1c1f4b976aba4eb040e443b2d02e7fe2c5542034
run: https://github.com/NDevTK/APIClient/actions/runs/51292348947 attempt 1

- plain ABORT(134): 1
- plain FAIL: 2
- plain PASS: 17
- plain TIMEOUT: 2
- replay PASS: 1
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main bca65e00e42411acc5de886368f0216e5f7a0876:
* plain:firecond FAIL
* plain:pocgates FAIL
* plain:stateattack TIMEOUT
* plain:storedxss ABORT(134)
* replay:stateattack UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | candbase | TIMEOUT | 421 | @H cbase-fired=0 => INCOMPLETE |
| plain | firecond | FAIL | 141 | @H fc-none=1 fc-absent=0 fc-environment=1 fc-held=1 fc-failed=1 fc-answered=1 fc-unread=1 fc-input=1 => FAIL |
| plain | pocgates | FAIL | 7 | @H pg-gated=1 pg-gates-poc=1 pg-stored=1 pg-stored-pre=0 pg-gates-input=1 pg-stored-input=1 pg-stored-assumes=0 => FAIL |
| plain | stateattack | TIMEOUT | 421 | @H sa-cookie-stated=0 sa-item-stated=1 sa-json-stated=0 => INCOMPLETE |
| plain | storedxss | ABORT(134) | 269 | @E {"phase":"assert","cond":"doc->parser != NULL","at":"engine/host/browser/core/html/html_parse.c:513","reason":"html-parse-oom: a document's HTML parser could not be created, so the document cannot be parsed at all — every flow in this instance reads the DOM this parse produces"} |
| replay | stateattack | UNSCORED | 345 | UNSCORED, plain unscored (timed out at 120 s) |

passes, with seconds:
plain:indexgate(6) plain:recordrank(18) plain:attrsink(37) plain:requestsink(65) plain:windowname(6) plain:absentarm(6) plain:hashsinks(7) plain:envbeside(6) plain:msgchain(6) plain:framesink(7) plain:replysrc(5) plain:pieceslice(6) plain:statesinks(8) plain:storearm(5) plain:typedinput(6) plain:mixedroot(4) plain:witnessclass(4) replay:framesink(21) 
