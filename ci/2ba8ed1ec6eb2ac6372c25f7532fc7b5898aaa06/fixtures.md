# native fixture documents
revision: 2ba8ed1ec6eb2ac6372c25f7532fc7b5898aaa06
run: https://github.com/NDevTK/APIClient/actions/runs/51494952528 attempt 1

- plain FAIL: 1
- plain PASS: 5
- replay PASS: 1
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 527dd92fd9b4211250c09b8452fa10ac84006ac2:
* plain:emojifont FAIL
* replay:emojifont UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | emojifont | FAIL | 12 | @H emoji-width=1 emoji-paint=0 => FAIL |
| replay | emojifont | UNSCORED | 27 | UNSCORED, plain FAIL (FAIL: emoji-paint — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:bgimage(16) plain:pngdecode(30) plain:paintdecode(18) plain:webfont(19) plain:canvasimg(19) replay:webfont(194) 
