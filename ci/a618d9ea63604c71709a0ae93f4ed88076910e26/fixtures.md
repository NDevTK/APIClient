# native fixture documents
revision: a618d9ea63604c71709a0ae93f4ed88076910e26
run: https://github.com/NDevTK/APIClient/actions/runs/51382430468 attempt 1

- plain ABORT(134): 2
- plain PASS: 12
- replay FAIL: 1
- replay PASS: 1
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* plain:framescroll ABORT(134)
* plain:scrollbarkept ABORT(134)
* replay:scrollbarkept UNSCORED
* replay:scrollbars FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | framescroll | ABORT(134) | 4 | @WHY {"phase":"assert","cond":"costs    sizing_reads_tell_of_bars(s->reads)","at":"engine/host/browser/core/layout/layout_job.c:1241","reason":"css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #3 of <html> (display `block`), served, costs what it does not where nothing else was asked before: a charge its computation makes depends on what the job held already, or is made in no account of its own (core/layout/layout_cost.h)"} |
| plain | scrollbarkept | ABORT(134) | 3 | @WHY {"phase":"assert","cond":"costs    sizing_reads_tell_of_bars(s->reads)","at":"engine/host/browser/core/layout/layout_job.c:1241","reason":"css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\"' scroll bars of one container #3 of <html> (display `block`), served, costs what it does not where nothing else was asked before: a charge its computation makes depends on what the job held already, or is made in no account of its own (core/layout/layout_cost.h)"} |
| replay | scrollbarkept | UNSCORED | 14 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"costs    sizing_reads_tell_of_bars(s->reads)","at":"engine/host/browser/core/layout/layout_job.c:1241","reason":"css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\) |
| replay | scrollbars | FAIL | 18 | FAIL — ram OK; park OK; resume OK; same OK; slice FAIL (@WHY {"phase":"assert","cond":"costs    sizing_reads_tell_of_bars(s->reads)","at":"engine/host/browser/core/layout/layout_job.c:1241","reason":"css-overflow-3 §5.1 \"Scrollbar Contributions to Sizing\) |

passes, with seconds:
plain:personscroll(4) plain:gridrowmin(4) plain:lazyimg(4) plain:frameviewport(4) plain:clientextent(9) plain:scrollarea(6) replay:colwrap(17) plain:scrollbars(4) plain:colwrap(4) plain:sticky(6) plain:scrollicb(4) plain:listbox(5) plain:ioclip(43) 
