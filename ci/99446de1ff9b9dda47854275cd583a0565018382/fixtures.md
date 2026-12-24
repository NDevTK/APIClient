# native fixture documents
revision: 99446de1ff9b9dda47854275cd583a0565018382
run: https://github.com/NDevTK/APIClient/actions/runs/51500676934 attempt 1

- plain ABORT(134): 1
- plain PASS: 7
- replay PASS: 1
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 527dd92fd9b4211250c09b8452fa10ac84006ac2:
* plain:imgfallback ABORT(134)
* replay:imgfallback UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | imgfallback | ABORT(134) | 72 | @WHY {"phase":"assert","cond":"no unpriced span is open","at":"engine/host/browser/core/layout/layout_job.c:1536","reason":"a stacked layout question was deferred inside an assert's condition or a dev build's second derivation — the entry it leaves on the job is one a release build does not have. Read what the job already holds (a peek), or ask under the drive before the check"} |
| replay | imgfallback | UNSCORED | 499 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"no unpriced span is open","at":"engine/host/browser/core/layout/layout_job.c:1536","reason":"a stacked layout question was deferred inside an assert's condition or a dev) |

passes, with seconds:
plain:imgpending(6) plain:webfont(7) plain:pngdecode(23) plain:emojifont(7) plain:imgmove(8) plain:canvasimg(8) plain:bgimage(10) replay:emojifont(18) 
