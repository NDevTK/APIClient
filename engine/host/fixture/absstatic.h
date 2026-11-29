/* The absolutely positioned flex and grid child document (`absstatic`): css-position-3 §3.5.3 "Calculating the Static
   Position and the “Static-Position Rectangle”" for a box with `auto` insets whose static-position containing
   block is a flex container (css-flexbox-1 §4.1 "Absolutely-Positioned Flex Children": the sole item's
   `justify-content` place on the main axis, its `align-self` in the content edges on the cross axis) or a grid
   container (css-grid-1 §9.2 "With a Grid Container as Parent": `justify-self`/`align-self` in the content
   edges, or in the padding edges where the grid is also the containing block), aligned by css-position-3
   §3.5.1 "Resolving auto Insets"' three arms. The root and the body are column flex containers, so the first
   row's box has no block container ancestor. One of test_forced.c's exploring documents (its TF_DOCS table).
   Each row reports a box's border box and its offset from its parent's, WxH@X_Y; Chrome for Testing
   155.0.8059.84 gives every value expected. It ends with TF_CANVAS_INK, which test_forced.c defines before
   including it. */
#ifndef ENGINE_HOST_FIXTURE_ABSSTATIC_H
#define ENGINE_HOST_FIXTURE_ABSSTATIC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ABSSTATIC[] =
    "<!doctype html><html style=\"display:flex;flex-direction:column;position:relative;margin:0\"><head><style>"
    ".f{display:flex;width:300px;height:100px}.g{display:grid;width:300px;height:100px}"
    ".a{position:absolute;width:50px;height:20px}.k{width:30px;height:10px}"
    "</style></head><body style=\"margin:0;display:flex;flex-direction:column;position:relative\">"
    "<div id=n style=\"position:absolute;width:100px;height:50px;display:flex\"></div>"
    "<div>"
    "<div class=f style=\"justify-content:center\"><div id=s1 class=a></div></div>"
    "<div class=f style=\"align-items:center\"><div id=s2 class=a></div></div>"
    "<div class=f style=\"flex-direction:column;align-items:center\"><div id=s3 class=a style=\"justify-self:end\"></div></div>"
    "<div class=f style=\"justify-content:flex-end\"><div id=s4 class=a></div></div>"
    "<div class=f style=\"flex-direction:row-reverse;justify-content:space-between\"><div id=s5 class=a></div></div>"
    "<div class=f style=\"justify-content:center;align-items:center\"><div id=s6 style=\"position:absolute\"><div class=k></div></div></div>"
    "<div class=f style=\"justify-content:space-around\"><div id=s7 class=a></div></div>"
    "<div class=f style=\"justify-content:center\"><div id=s8 class=a style=\"margin-left:10px;margin-right:auto\"></div></div>"
    "<div class=f style=\"padding:7px 0 0 9px;border:3px solid\"><div id=s9 class=a></div></div>"
    "<div class=f><div id=s10 style=\"position:absolute;width:50px;align-self:stretch\"></div></div>"
    "<div class=f style=\"align-items:flex-end\"><div id=s11 class=a style=\"align-self:baseline\"></div></div>"
    "<div class=f style=\"align-items:last baseline\"><div id=s12 class=a></div></div>"
    "<div class=f style=\"align-items:center;direction:rtl\"><div id=s13 class=a></div></div>"
    "<div class=f style=\"justify-content:center;align-items:end\"><div id=s14 style=\"position:absolute;margin:0 auto\"><div class=k></div></div></div>"
    "<div class=f style=\"flex-direction:column;align-items:end;direction:rtl\"><div id=s15 class=a></div></div>"
    "<div class=f style=\"flex-direction:column-reverse\"><div id=s16 class=a></div></div>"
    "<div class=f style=\"justify-content:safe center\"><div id=s17 style=\"position:absolute;width:400px;height:5px\"></div></div>"
    "<div style=\"position:relative;padding:20px;width:300px\"><div class=f style=\"justify-content:center;align-items:center\"><div id=s18 class=a></div></div></div>"
    "<div class=g style=\"justify-items:center;align-items:center\"><div id=t1 class=a></div></div>"
    "<div class=g><div id=t2 class=a style=\"justify-self:end;align-self:center\"></div></div>"
    "<div class=g style=\"grid-template-columns:100px 100px;justify-content:end\"><div id=t3 class=a></div></div>"
    "<div class=g style=\"position:relative;padding:10px;justify-items:center\"><div id=t4 class=a></div></div>"
    "<div class=g style=\"padding:10px 0 0 20px\"><div id=t5 class=a></div></div>"
    "<div class=f style=\"flex-direction:column;direction:rtl\"><div id=s19 class=a style=\"direction:ltr;align-self:baseline\"></div></div>"
    "<div class=f style=\"flex-direction:column;direction:rtl\"><div id=s20 class=a style=\"direction:ltr;align-self:last baseline\"></div></div>"
    "<div class=g style=\"justify-items:center\"><div id=t6 style=\"position:absolute\"><div class=k></div></div></div>"
    "<div class=g><div id=t7 class=a style=\"justify-self:stretch;align-self:stretch\"></div></div>"
    "<div class=g style=\"justify-items:center\"><div id=t8 class=a style=\"grid-column:2\"></div></div>"
    "<div class=g style=\"direction:rtl\"><div id=t9 class=a></div></div>"
    "<div class=g style=\"direction:rtl\"><div id=t10 class=a style=\"direction:ltr;justify-self:baseline\"></div></div>"
    "<div class=g style=\"direction:rtl\"><div id=t11 class=a style=\"direction:ltr;justify-self:last baseline\"></div></div>"
    "</div>"
    "<script>"
    "function Z(i){var e=document.getElementById(i),r=e.getBoundingClientRect(),p=e.parentElement.getBoundingClientRect();return r.width+'x'+r.height+'@'+(r.left-p.left)+'_'+(r.top-p.top);}"
    "var q='n='+Z('n'),i;for(i=1;i<=20;i++)q+='&s'+i+'='+Z('s'+i);for(i=1;i<=11;i++)q+='&t'+i+'='+Z('t'+i);"
    "fetch('/api/absstatic?'+q);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
