/* The cell placement document: CSS 2.1 §17.5.3 "Table height algorithms". Each value is Chrome 159.0.8154.112's for this page's
   own bytes.
   - `place`: each table's height and how far below its top the lines of its cells are, under each `vertical-align`, a declared
     height, a baseline row, a spanning cell and borders.
   - `size`: the resolved `width` and `height` of columns, column groups, row groups and a cell with a declared height.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CELLALIGN_H
#define ENGINE_HOST_FIXTURE_CELLALIGN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CELLALIGN[] =
    "<!doctype html><html><head><style>"
    "body{margin:0;font:20px/20px Arial}table{border-spacing:0}td{padding:0}i{display:block;width:20px;height:20px}"
    "</style></head><body>"
    "<table><tr><td style=\"vertical-align:baseline\"><span>x</span><td style=\"vertical-align:baseline\"><table><tr><td style=\"pad"
    "ding:7px 0\"><span>x</span></table><td style=\"vertical-align:baseline;font-size:40px;line-height:40px\"><span>x</span></tabl"
    "e><table><tr><td><div style=\"height:60px;width:10px\"></div><td><span>x</span><td style=\"vertical-align:top\"><span>x</span>"
    "<td style=\"vertical-align:bottom\"><span>x</span><td style=\"vertical-align:baseline\"><span>x</span></table><table><tr><td c"
    "lass=h style=\"height:44px;padding:1px\"><span>x</span></table><table><tr><td style=\"height:44px;padding:1px;box-sizing:bord"
    "er-box\"><span>x</span></table><table><tr style=\"vertical-align:baseline\"><td style=\"font-size:40px;line-height:40px\"><span"
    ">x</span><td><span>x</span><td style=\"padding-top:5px\"><span>x</span><td><i></i></table><table><tr><td rowspan=2><span>x</"
    "span><td><i></i><tr><td><i></i></table><table><tr style=\"height:50px\"><td valign=middle style=\"border:3px solid;padding:2p"
    "x 0 5px\"><span>x</span></table><table><tr><td><div style=\"height:60px;width:10px\"></div><td><div style=\"display:inline-blo"
    "ck;height:10px;width:5px\"></div><span>x</span><br><span>x</span></table><table class=s><col style=\"width:77px\"><col><tbody"
    " style=\"height:51px\"><tr><td><span>x</span><td><span>x</span></table><table class=s><colgroup style=\"width:60px\"><tr><td><"
    "span>x</span><td><span>x</span></table><table class=s style=\"border-spacing:4px;height:90px\"><colgroup><col><col></colgrou"
    "p><tr><td>x<td>y<tr><td>z</table>"
    "<script>"
    "var D=document,U='/api/cal/',o=[],r,s,i,j,t=D.getElementsByTagName('table'),b;for(i=0;i<t.length;i++){s=t[i].getElementsBy"
    "TagName('span');b=t[i].getBoundingClientRect();r=[b.height];for(j=0;j<s.length;j++)r.push(Math.round(s[j].getBoundingClien"
    "tRect().top-b.top));o.push(r.join(' '))}fetch(U+'place?v='+encodeURIComponent(o.join('|')));o=[];s=D.querySelectorAll('.h,"
    ".s col,.s colgroup,.s tbody');for(i=0;i<s.length;i++){b=getComputedStyle(s[i]);o.push(s[i].tagName+Math.round(parseFloat(b"
    ".width))+'x'+Math.round(parseFloat(b.height)))}fetch(U+'size?v='+encodeURIComponent(o.join('|')))"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
