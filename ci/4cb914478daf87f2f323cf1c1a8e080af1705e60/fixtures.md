# native fixture documents
revision: 4cb914478daf87f2f323cf1c1a8e080af1705e60
run: https://github.com/NDevTK/APIClient/actions/runs/51508980734 attempt 1

- plain FAIL: 2
- plain PASS: 20
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main 527dd92fd9b4211250c09b8452fa10ac84006ac2:
* plain:imgfallback FAIL
* plain:lineface FAIL
* replay:imgfallback UNSCORED
* replay:lineface UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | imgfallback | FAIL | 7 | @H image-fallback=0 => FAIL |
| plain | lineface | FAIL | 5 | @H line-fallback-face=0 => FAIL |
| replay | imgfallback | UNSCORED | 24 | UNSCORED, plain FAIL (FAIL: image-fallback — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |
| replay | lineface | UNSCORED | 15 | UNSCORED, plain FAIL (FAIL: line-fallback-face — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:imgpending(6) plain:platform(8) plain:gencontent(8) plain:webfont(11) plain:textwrap(10) plain:bidiorder(6) plain:fontstyle(6) plain:varfont(6) plain:imgerronce(5) plain:pngdecode(27) plain:canvasimg(5) plain:emojifont(5) plain:bgimage(8) plain:imgmove(6) plain:textjustify(6) plain:texttransform(7) plain:shapewidth(5) plain:fontload(4) plain:imagebutton(4) plain:msgimgload(4) 
