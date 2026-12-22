# native fixture documents
revision: 742a5c764f376ce98962c74dccaf92101449120c
run: https://github.com/NDevTK/APIClient/actions/runs/51109076890 attempt 1

- plain FAIL: 4
- plain PASS: 29
- plain TIMEOUT: 2
- replay UNSCORED: 2

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | fitcontrol | FAIL | 9 | @H fitcontrol-controls=1 fitcontrol-inner=1 fitcontrol-margins=1 fitcontrol-content=1 fitcontrol-fine=0 fitcontrol-floats=1 fitcontrol-items=1 => FAIL |
| plain | fontload | TIMEOUT | 420 | @H font-load-used=1 font-load-composite=1 font-load-format=1 font-load-sheet-relative=1 font-load-painted=1 font-load-data=1 font-weight-normal=1 font-weight-600=1 font-style-italic=1 font-same-style-later=1 font-weight-range=1 font-width-condensed=1 font-weight-auto-bold=1 font-unused=1 font-display-none=1 font-out-of-range=1 font-composite-other=1 font-installed-first=1 font-format-unknown=1 font-space-only=1 font-weight-normal-other=1 font-weight-600-other=1 font-style-italic-other=1 font-same-style-earlier=0 font-width-condensed-other=1 font-weight-auto-other=1 => INCOMPLETE |
| plain | personact | FAIL | 5 | @H pa-acts-numbered=0 pa-click=0 => FAIL |
| plain | personpointer | TIMEOUT | 420 | @H pp-1-move=0 pp-2-move=0 pp-3-move=0 pp-4-move=0 pp-5-press=0 pp-6-move=0 pp-7-release=0 pp-8-move=0 pp-9-press=0 pp-10-move=0 pp-11-release=0 pp-12-move=0 pp-13-press=0 pp-14-move=0 pp-15-release=0 pp-16-press=0 pp-17-release=0 pp-18-press=0 pp-19-release=0 pp-20-press=0 pp-21-press=0 pp-22-release=0 pp-23-release=0 pp-24-move=0 pp-25-press=0 pp-26-release=0 pp-27-move=0 pp-28-press=0 pp-29-release=0 pp-30-move=0 pp-leave=0 => INCOMPLETE |
| plain | quotes | FAIL | 40 | @H quote-depth=0 quote-auto=0 quote-ua=1 style-containment-scope=0 => FAIL |
| plain | webfont | FAIL | 27 | @H wf-format=1 wf-source=1 wf-range=1 wf-weight=1 wf-metrics=0 wf-canvas=1 wf-fork-first=1 wf-fork-second=1 => FAIL |
| replay | personact | UNSCORED | 15 | UNSCORED, plain FAIL (FAIL: pa-acts-numbered pa-click — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |
| replay | webfont | UNSCORED | 238 | UNSCORED, plain FAIL (FAIL: wf-metrics — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |

passes, with seconds:
plain:framefocus(5) plain:inputparts(7) plain:childsize(15) plain:canvasimg(6) plain:framefocusin(6) plain:buttonlayout(6) plain:eventwhich(12) plain:fontvariant(14) plain:controlstyled(15) plain:flextext(21) plain:actspress(5) plain:menulist(9) plain:gentext(21) plain:texttransform(4) plain:personwheel(4) plain:listbox(12) plain:pointerevents(5) plain:histframe(7) plain:bgimage(19) plain:pointercap(17) plain:imagescale(28) plain:personrelay(3) plain:flexnest10(4) plain:cssshadow(4) plain:controlpaint(12) plain:multicol(12) plain:refire(14) plain:refireact(5) plain:gridtext(9) 
