# native fixture documents
revision: fa47d0b80fda959bf565f670ae36d6dfd670432b
run: https://github.com/NDevTK/APIClient/actions/runs/51407306828 attempt 1

- plain FAIL: 1
- plain PASS: 15
- plain TIMEOUT: 2
- replay PASS: 3
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* plain:svgclientrects FAIL
* plain:svgtext TIMEOUT
* plain:zoom TIMEOUT
* replay:svgclientrects UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | svgclientrects | FAIL | 7 | @H svgclientrects-rect=1 svgclientrects-stroke=1 svgclientrects-circle=1 svgclientrects-line=1 svgclientrects-path=0 svgclientrects-zero=1 svgclientrects-turn=1 svgclientrects-css=1 svgclientrects-group=1 svgclientrects-groupskip=1 svgclientrects-groupempty=1 svgclientrects-viewbox=1 svgclientrects-slice=1 svgclientrects-none=1 svgclientrects-nested=0 svgclientrects-use=1 svgclientrects-usegroup=1 svgclientrects-hidden=1 svgclientrects-clip=1 svgclientrects-text=1 svgclientrects-textg=1 svgclientrects-image=1 svgclientrects-foreign=1 svgclientrects-switch=1 svgclientrects-unknown=1 svgclientre |
| plain | svgtext | TIMEOUT | 420 | @H svgtext-plain=0 svgtext-middle=0 svgtext-end=1 svgtext-origin=0 svgtext-list=0 svgtext-shift=0 svgtext-percent=1 svgtext-error=0 svgtext-tspan=0 svgtext-nearest=0 svgtext-chunks=0 svgtext-turn=1 svgtext-turns=0 svgtext-space=0 svgtext-kept=0 svgtext-break=0 svgtext-db-auto=0 svgtext-db-middle=0 svgtext-db-central=0 svgtext-db-hanging=0 svgtext-db-mathematical=0 svgtext-db-ideographic=0 svgtext-db-text-before-edge=0 svgtext-db-text-after-edge=0 svgtext-ab=0 svgtext-ab-tspan=1 svgtext-sub=1 svgtext-super=0 svgtext-spacing=0 svgtext-size=0 svgtext-scale=1 svgtext-hidden=0 svgtext-rtl=1 svgtext |
| plain | zoom | TIMEOUT | 420 | @H zoom-g0=1 zoom-g1=1 zoom-g2=1 zoom-g3=1 zoom-g4=1 zoom-g5=1 zoom-g6=1 zoom-g7=1 zoom-g8=1 zoom-g9=1 zoom-g10=1 zoom-g11=1 zoom-g12=1 zoom-g13=1 zoom-g14=1 zoom-g15=1 zoom-b0=0 zoom-b1=1 zoom-b2=0 zoom-b3=1 zoom-b4=0 zoom-b5=1 zoom-b6=0 zoom-b7=1 zoom-u0=0 zoom-u1=1 zoom-u2=0 zoom-i0=1 zoom-i1=1 zoom-i2=1 zoom-i3=1 zoom-r1=1 zoom-r2=1 zoom-r3=0 zoom-r4=0 zoom-f0=0 zoom-f1=1 zoom-f2=1 zoom-p0=1 zoom-s0=1 zoom-l0=1 zoom-l1=1 zoom-l2=1 zoom-t0=1 zoom-a0=1 zoom-c0=1 zoom-o0=1 => INCOMPLETE |
| replay | svgclientrects | UNSCORED | 16 | UNSCORED, plain FAIL (FAIL: svgclientrects-path svgclientrects-nested — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diag) |

passes, with seconds:
plain:scrollbargutter(6) plain:scrollbarkept(8) plain:cellpercent(6) plain:svguse(6) plain:svgres(7) plain:svgattr(5) plain:fragxml(5) replay:webkitscrollbar(19) replay:cellpercent(21) plain:scrollmargin(6) plain:subgrid(7) plain:webkitscrollbar(7) plain:textcontents(6) plain:svgtransformable(7) plain:xheight(8) plain:svgimagepaint(9) plain:scrollarea(6) replay:subgrid(19) 
