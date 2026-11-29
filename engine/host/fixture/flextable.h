/* The table item document (`flextable`): a table as a flex item and as a grid item. css-flexbox-1 §4 "Flex
   Items" makes the table wrapper box the item, sized as if its captions were part of the table box's border and
   padding, and css-tables-3 §3.11 "Positioning of cells, captions and other internal table boxes" stacks the
   captions and the table box inside it. Row and column flex containers, top and bottom captions, grid rows the
   table sizes and is stretched to, a stretched, a growing, a caption-wide, a min-content-floored and an
   auto-margined item. One of test_forced.c's exploring documents (its TF_DOCS table). Each row reports a box's
   border box and its offset in its container, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value
   expected. It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLEXTABLE_H
#define ENGINE_HOST_FIXTURE_FLEXTABLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLEXTABLE[] =
    "<!doctype html><html><body style=\"margin:0\">"
    "<div id=c1 style=\"display:flex;align-items:center;width:300px\"><div style=\"height:80px;width:10px\"></div>"
    "<table id=a1 style=\"border-spacing:0\"><tr><td><div style=\"height:30px;width:20px\"></div></td></tr></table>"
    "</div>"
    "<div id=c2 style=\"display:flex;width:300px\"><table id=a2 style=\"border-spacing:0;border:3px solid;"
    "padding:4px\"><tr><td><div style=\"height:30px;width:20px\"></div></td></tr></table></div>"
    "<div id=c3 style=\"display:flex;align-items:flex-start;width:300px\"><table id=a3 style=\"border-spacing:2px\">"
    "<caption id=b3 style=\"height:12px\"></caption><tr><td><div style=\"height:30px;width:20px\"></div></td></tr>"
    "</table></div>"
    "<div id=c4 style=\"display:flex;flex-direction:column;width:300px\"><table id=a4 style=\"border-spacing:0;"
    "border:2px solid\"><tr><td><div style=\"height:30px;width:20px\"></div></td></tr><tr><td>"
    "<div style=\"height:30px;width:20px\"></div></td></tr></table><div id=b4 style=\"height:5px\"></div></div>"
    "<div id=c5 style=\"display:grid;grid-template-columns:100px\"><table id=a5 style=\"border-spacing:0;"
    "padding:3px\"><tr><td><div style=\"height:30px;width:20px\"></div></td></tr></table>"
    "<div id=b5 style=\"height:5px\"></div></div>"
    "<div id=c6 style=\"display:flex;align-items:flex-end;width:300px\"><div style=\"height:80px;width:10px\"></div>"
    "<table id=a6 style=\"border-spacing:0;border:1px solid\"><caption id=b6 style=\"caption-side:bottom;"
    "height:7px\"></caption><tr><td><div style=\"height:30px;width:20px\"></div></td></tr></table></div>"
    "<div id=c7 style=\"display:flex;width:300px\"><div style=\"height:80px;width:10px\"></div>"
    "<table id=a7 style=\"border-spacing:0;border:1px solid\"><caption id=b7 style=\"height:6px\"></caption><tr>"
    "<td><div style=\"height:30px;width:20px\"></div></td></tr></table></div>"
    "<div id=c8 style=\"display:flex;width:300px;align-items:flex-start\"><table id=a8 style=\"border-spacing:0;"
    "flex-grow:1;padding:2px\"><tr><td><div style=\"height:10px;width:20px\"></div></td><td>"
    "<div style=\"height:10px;width:40px\"></div></td></tr></table></div>"
    "<div id=c9 style=\"display:flex;width:300px;align-items:flex-start\"><table id=a9 style=\"border-spacing:0;"
    "margin:5px 7px\"><caption id=b9><div style=\"width:90px;height:4px\"></div></caption><tr><td>"
    "<div style=\"height:10px;width:20px\"></div></td></tr></table></div>"
    "<div id=c10 style=\"display:flex;width:50px;align-items:flex-start\"><table id=a10 style=\"border-spacing:0\">"
    "<tr><td><div style=\"height:10px;width:80px\"></div></td></tr></table>"
    "<div id=b10 style=\"width:30px;height:5px\"></div></div>"
    "<div id=c11 style=\"display:grid;grid-template-columns:100px;grid-template-rows:60px\"><table id=a11 "
    "style=\"border-spacing:0;border:2px solid\"><caption id=b11 style=\"height:8px\"></caption><tr><td>"
    "<div style=\"height:10px;width:20px\"></div></td></tr></table></div>"
    "<div id=c12 style=\"display:flex;flex-direction:column;height:100px;width:200px\"><table id=a12 "
    "style=\"border-spacing:0;flex-grow:1\"><tr><td><div style=\"height:10px;width:20px\"></div></td></tr></table>"
    "</div>"
    "<div id=c14 style=\"display:flex;width:50px;align-items:center\"><table id=a14 style=\"border-spacing:0;flex:1;"
    "min-width:0\"><tr><td><div style=\"height:10px;width:80px\"></div></td></tr></table>"
    "<div id=b14 style=\"flex:1;min-width:0;height:5px\"></div></div>"
    "<div id=c16 style=\"display:flex;width:300px;align-items:flex-start\"><table id=a16 style=\"border-spacing:0;"
    "margin:auto 0 0 auto;border:1px solid\"><tr><td><div style=\"height:10px;width:30px\"></div></td></tr></table>"
    "<div id=b16 style=\"height:40px;width:5px\"></div></div>"
    "<script>"
    "function E(i){return document.getElementById(i).getBoundingClientRect();}"
    "function Z(i,c){var r=E(i),p=E(c);return r.width+'x'+r.height+'@'+(r.left-p.left)+'_'+(r.top-p.top);}"
    "function H(i){var r=E(i);return r.width+'x'+r.height;}"
    "var q='',k='c1 a1:c1 c2 a2:c2 c3 a3:c3 b3:c3 c4 a4:c4 b4:c4 c5 a5:c5 b5:c5 c6 a6:c6 b6:c6 "
    "c7 a7:c7 b7:c7 c8 a8:c8 c9 a9:c9 b9:c9 c10 a10:c10 b10:c10 c11 a11:c11 b11:c11 c12 a12:c12 "
    "c14 a14:c14 b14:c14 c16 a16:c16 b16:c16'.split(' '),i,s;"
    "for(i=0;i<k.length;i++){s=k[i].split(':');q+=(i?'&':'')+s[0]+'='+(s[1]?Z(s[0],s[1]):H(s[0]));}"
    "fetch('/api/flextable?'+q);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
