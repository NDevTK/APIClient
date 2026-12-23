# native fixture documents
revision: 667572cbcea535e55998de4d84d51a134f87442c
run: https://github.com/NDevTK/APIClient/actions/runs/51442521010 attempt 1

- plain ABORT(134): 2
- plain PASS: 9
- replay PASS: 1
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* plain:displaylock ABORT(134)
* plain:displaylockauto ABORT(134)
* replay:displaylockauto UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | displaylock | ABORT(134) | 6 | @WHY {"phase":"assert","cond":"unreachable","at":"engine/host/browser/core/layout/scrolling_area.c:758","reason":"<span> (display `inline`): CSSOM VIEW §2 \"Terminology\"'s SCROLLING AREA was asked for a NON-REPLACED INLINE box. §2's element row seeds both of its beginning edges with \"the element's top padding edge\" and \"the element's left padding edge\" and folds the same padding edge into each ending extreme, and CSS 2.2 §9.4.2 gives this box one padding edge PER FRAGMENT rather than one — §10.3.1 \"Inline, non-replaced elements\" (\"the 'width' property does not apply\") and §10.6 |
| plain | displaylockauto | ABORT(134) | 297 | @WHY {"phase":"assert","cond":"!thread_work_residency_open()","at":"engine/host/browser/core/layout/layout_job.c:1578","reason":"a residency span answered a layout question the job's path never paid for, so the re-derivation computed work its no-pressure twin charged elsewhere: a paid answer's body asked what it did not ask when it was paid for"} |
| replay | displaylockauto | UNSCORED | 506 | UNSCORED, plain unscored (timed out at 120 s) |

passes, with seconds:
plain:displaylockpaint(6) plain:isolation(6) plain:scrollbars(4) plain:csstransition(6) plain:ioclip(46) plain:joincompose(18) plain:gridcontain(21) plain:textcontents(22) plain:inputparts(14) replay:joincompose(37) 
