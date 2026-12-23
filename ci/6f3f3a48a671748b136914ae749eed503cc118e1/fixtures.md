# native fixture documents
revision: 6f3f3a48a671748b136914ae749eed503cc118e1
run: https://github.com/NDevTK/APIClient/actions/runs/51411777031 attempt 1

- plain PASS: 18
- plain TIMEOUT: 2
- replay PASS: 1
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main ef096ee8bea1b42b550e137b7dd1dcd15b6d7eec:
* plain:svgtext TIMEOUT
* plain:zoom TIMEOUT
* replay:svgtext UNSCORED
* replay:zoom UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | svgtext | TIMEOUT | 420 | @H svgtext-plain=1 svgtext-middle=1 svgtext-end=1 svgtext-origin=1 svgtext-list=1 svgtext-shift=1 svgtext-percent=1 svgtext-error=1 svgtext-tspan=1 svgtext-nearest=1 svgtext-chunks=1 svgtext-turn=1 svgtext-turns=1 svgtext-space=1 svgtext-kept=1 svgtext-break=1 svgtext-db-auto=1 svgtext-db-middle=1 svgtext-db-central=1 svgtext-db-hanging=1 svgtext-db-mathematical=1 svgtext-db-ideographic=1 svgtext-db-text-before-edge=1 svgtext-db-text-after-edge=1 svgtext-ab=1 svgtext-ab-tspan=1 svgtext-sub=1 svgtext-super=1 svgtext-spacing=1 svgtext-size=0 svgtext-scale=1 svgtext-hidden=1 svgtext-rtl=1 svgtext |
| plain | zoom | TIMEOUT | 421 | @H zoom-g0=1 zoom-g1=1 zoom-g2=1 zoom-g3=1 zoom-g4=1 zoom-g5=1 zoom-g6=1 zoom-g7=1 zoom-g8=1 zoom-g9=1 zoom-g10=1 zoom-g11=1 zoom-g12=1 zoom-g13=1 zoom-g14=1 zoom-g15=1 zoom-b0=1 zoom-b1=1 zoom-b2=1 zoom-b3=1 zoom-b4=1 zoom-b5=1 zoom-b6=1 zoom-b7=1 zoom-u0=0 zoom-u1=1 zoom-u2=1 zoom-i0=1 zoom-i1=1 zoom-i2=1 zoom-i3=1 zoom-r1=1 zoom-r2=1 zoom-r3=1 zoom-r4=1 zoom-f0=1 zoom-f1=1 zoom-f2=1 zoom-f3=0 zoom-p0=1 zoom-s0=1 zoom-l0=1 zoom-l1=1 zoom-l2=1 zoom-t0=1 zoom-a0=1 zoom-c0=1 zoom-o0=1 => INCOMPLETE |
| replay | svgtext | UNSCORED | 657 | UNSCORED, plain unscored (timed out at 120 s) |
| replay | zoom | UNSCORED | 652 | UNSCORED, plain unscored (timed out at 120 s) |

passes, with seconds:
plain:scrollbarkept(8) plain:scrollbars(11) plain:scrollbargutter(12) plain:cellpercent(7) plain:inputparts(7) plain:validity(7) plain:sticky(10) plain:flowborder(6) replay:svgclientrects(24) plain:webkitscrollbar(6) plain:scrollbarcolor(7) plain:subgrid(8) plain:scrollmargin(9) plain:svgclientrects(7) plain:xheight(7) plain:controlstate(7) plain:cellalign(6) plain:objectposition(5) plain:fragxml(5) 
