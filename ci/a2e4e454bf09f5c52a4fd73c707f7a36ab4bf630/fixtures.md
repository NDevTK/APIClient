# native fixture documents
revision: a2e4e454bf09f5c52a4fd73c707f7a36ab4bf630
run: https://github.com/NDevTK/APIClient/actions/runs/51506169988 attempt 1

- plain FAIL: 1
- plain PASS: 7
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 527dd92fd9b4211250c09b8452fa10ac84006ac2:
* plain:imgfallback FAIL
* replay:imgfallback UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | imgfallback | FAIL | 22 | @H image-fallback=0 => FAIL |
| replay | imgfallback | UNSCORED | 47 | UNSCORED, plain FAIL (FAIL: image-fallback — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:imgpending(21) plain:webfont(23) plain:pngdecode(42) plain:emojifont(22) plain:imgmove(23) plain:canvasimg(23) plain:bgimage(23) 
