/* The grid flow document (`gridflow`): css-grid-1 §8.5 "Grid Item Placement Algorithm" under each value of §7.7
   "Automatic Placement: the grid-auto-flow property": column flow, whose rows and columns swap, dense packing in
   either flow, items locked to a row or a column that outrun the implicit grid, items with only a minor-axis
   position, two empty grids, which have no tracks, and css-grid-1 §8.4's placement shorthands cascaded against
   their longhands, with their CSSOM serializations. One of test_forced.c's exploring documents (its TF_DOCS
   table). Each row reports a box's border box and its offset in its parent, WxH@X_Y; Chrome for Testing
   155.0.8059.84 gives every value expected. It ends with TF_CANVAS_INK, which test_forced.c defines before
   including it. */
#ifndef ENGINE_HOST_FIXTURE_GRIDFLOW_H
#define ENGINE_HOST_FIXTURE_GRIDFLOW_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDFLOW[] =
    "<!doctype html><html><head><style>.g{display:grid;grid-auto-rows:10px;grid-auto-columns:20px;width:300px;"
    "margin-bottom:5px}"
    ".pa{grid-area:3 / 1}.pb{grid-column-end:span 3}#p4{grid-column:3}</style></head>"
    "<body style=\"margin:0\">"
    "<div class=g style=\"grid-auto-flow:column;grid-template-rows:10px 10px\"><div id=a1></div><div id=a2></div>"
    "<div id=a3></div><div id=a4></div><div id=a5></div></div>"
    "<div class=g style=\"grid-auto-flow:column\"><div id=b1></div><div id=b2></div><div id=b3></div></div>"
    "<div class=g style=\"grid-auto-flow:column;grid-template-rows:10px 10px 10px\">"
    "<div id=c1 style=\"grid-row:span 2\"></div><div id=c2 style=\"grid-row:span 2\"></div><div id=c3></div></div>"
    "<div class=g style=\"grid-auto-flow:row dense;grid-template-columns:repeat(3,20px)\">"
    "<div id=d1 style=\"grid-column:span 2\"></div><div id=d2 style=\"grid-column:span 2\"></div><div id=d3></div>"
    "</div>"
    "<div class=g style=\"grid-auto-flow:dense column;grid-template-rows:repeat(3,10px)\">"
    "<div id=e1 style=\"grid-row:span 2\"></div><div id=e2 style=\"grid-row:span 2\"></div><div id=e3></div></div>"
    "<div class=g style=\"grid-template-columns:20px 20px\"><div id=f1 style=\"grid-row:1\"></div>"
    "<div id=f2 style=\"grid-row:1\"></div><div id=f3 style=\"grid-row:1\"></div><div id=f4></div></div>"
    "<div class=g style=\"grid-template-columns:repeat(4,20px)\"><div id=g1 style=\"grid-row:1;grid-column:2\"></div>"
    "<div id=g2 style=\"grid-row:1;grid-column:span 2\"></div><div id=g3 style=\"grid-row:1\"></div></div>"
    "<div class=g style=\"grid-auto-flow:dense;grid-template-columns:repeat(4,20px)\"><div id=h1 style=\"grid-row:1;"
    "grid-column:2\"></div><div id=h2 style=\"grid-row:1;grid-column:span 2\"></div><div id=h3 style=\"grid-row:1\">"
    "</div></div>"
    "<div class=g style=\"grid-auto-flow:column;grid-template-rows:10px 10px\"><div id=i1></div>"
    "<div id=i2 style=\"grid-row:1\"></div><div id=i3></div></div>"
    "<div class=g style=\"grid-auto-flow:column;grid-template-rows:10px 10px\"><div id=j1 style=\"grid-column:2\">"
    "</div><div id=j2></div><div id=j3></div></div>"
    "<div class=g style=\"grid-auto-flow:column dense;grid-template-rows:10px 10px\"><div id=k1></div>"
    "<div id=k2 style=\"grid-row:2;grid-column:2\"></div><div id=k3 style=\"grid-row:span 2\"></div><div id=k4></div>"
    "</div>"
    "<div class=g style=\"grid-auto-flow:column;grid-template-rows:10px 10px\"><div id=l1 style=\"grid-column:1\">"
    "</div><div id=l2 style=\"grid-column:1\"></div><div id=l3 style=\"grid-column:1\"></div></div>"
    "<div class=g style=\"grid-auto-flow:column;grid-template-rows:10px 10px\"><div id=m1 style=\"grid-row:2\"></div>"
    "<div id=m2 style=\"grid-row:1\"></div><div id=m3></div></div>"
    "<div class=g style=\"grid-auto-flow:dense;grid-template-columns:repeat(3,20px)\">"
    "<div id=n1 style=\"grid-column:3\"></div><div id=n2 style=\"grid-column:span 2\"></div>"
    "<div id=n3 style=\"grid-column:2\"></div><div id=n4></div></div>"
    "<div><div id=o1 class=g style=\"grid-template-columns:20px\"></div></div>"
    "<div><div id=o2 class=g style=\"grid-auto-flow:column\"></div></div>"
    "<div class=g style=\"grid-template-columns:repeat(4,20px)\">"
    "<div id=p1 style=\"grid-row:1;grid-column-start:3;grid-column:2\"></div>"
    "<div id=p2 style=\"grid-row:2;grid-column:1 / 3;grid-column-end:4\"></div>"
    "<div id=p3 class=pa style=\"grid-column-start:2\"></div><div id=p4 class=pb style=\"grid-row:4\"></div></div>"
    "<div id=pc style=\"grid-area:a;grid-column-end:3\"></div><div id=pd style=\"grid-row-start:a;grid-row-end:auto\">"
    "</div><div id=pe style=\"grid-area:a / auto / a\"></div>"
    "<script>"
    "function Z(i){var e=document.getElementById(i),r=e.getBoundingClientRect(),"
    "p=e.parentElement.getBoundingClientRect();return r.width+'x'+r.height+'@'+(r.left-p.left)+'_'+(r.top-p.top);}"
    "var q='',k=('a1 a2 a3 a4 a5 b1 b2 b3 c1 c2 c3 d1 d2 d3 e1 e2 e3 f1 f2 f3 f4 g1 g2 g3 '"
    "+'h1 h2 h3 i1 i2 i3 j1 j2 j3 k1 k2 k3 k4 l1 l2 l3 m1 m2 m3 n1 n2 n3 n4 o1 o2 p1 p2 p3 p4').split(' '),i;"
    "for(i=0;i<k.length;i++)q+=(i?'&':'')+k[i]+'='+Z(k[i]);"
    "function S(i,p){return document.getElementById(i).style[p].replace(/ \\/ /g,'~').replace(/ /g,'.');}"
    "q+='&pc='+S('pc','gridArea')+'&pd='+S('pd','gridRow')+'&pe='+S('pe','gridArea');"
    "fetch('/api/gridflow?'+q);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
