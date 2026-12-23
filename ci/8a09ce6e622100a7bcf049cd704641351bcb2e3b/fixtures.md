# native fixture documents
revision: 8a09ce6e622100a7bcf049cd704641351bcb2e3b
run: https://github.com/NDevTK/APIClient/actions/runs/51438634018 attempt 1

- plain ABORT(134): 2
- plain FAIL: 1
- plain PASS: 13
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* plain:displaylock ABORT(134)
* plain:displaylockauto ABORT(134)
* plain:displaylockpaint FAIL
* replay:displaylock UNSCORED
* replay:displaylockauto UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | displaylock | ABORT(134) | 19 | @WHY {"phase":"assert","cond":"!c->ex_has    (cty_of_concrete(c->example) & ty)","at":"engine/host/solver/concolic.c:9126","reason":"engine/host/solver/concolic.c:9155 minted a value whose example is of a type outside the set its algorithm fixes"} |
| plain | displaylockauto | ABORT(134) | 22 | @WHY {"phase":"assert","cond":"strcmp(now, held) == 0","at":"engine/host/browser/core/animation/css_transitions.c:382","reason":"a before-change style says `contain-intrinsic-height: none` where the element computes `auto none`: name what the value reads in ct_reader_of"} |
| plain | displaylockpaint | FAIL | 21 | @H displaylockpaint-h=1 displaylockpaint-b=0 displaylockpaint-s=1 displaylockpaint-a=0 displaylockpaint-i=0 displaylockpaint-u=0 displaylockpaint-t=0 displaylockpaint-o=0 => FAIL |
| replay | displaylock | UNSCORED | 35 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"!c->ex_has    (cty_of_concrete(c->example) & ty)","at":"engine/host/solver/concolic.c:9126","reason":"engine/host/solver/concolic.c:9155 minted a value whose example is ) |
| replay | displaylockauto | UNSCORED | 37 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"strcmp(now, held) == 0","at":"engine/host/browser/core/animation/css_transitions.c:382","reason":"a before-change style says `contain-intrinsic-height: none` where the e) |

passes, with seconds:
plain:fontstyle(22) plain:webfont(26) plain:inputparts(20) plain:scrollbars(19) plain:svgtext(28) plain:ioclip(66) plain:textcontents(19) plain:fontvariant(21) plain:fontload(22) plain:xheight(19) plain:gridcontain(17) plain:controlstate(18) plain:aspectratio(33) 
