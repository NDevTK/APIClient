/* The flex gap document (`flexgap`): CSS Gaps §2.1's `column-gap` and `row-gap` on flex containers, between
   adjacent flex items and between flex lines. Ten containers of fixed-size, glyph-free items, each in a block
   of fixed height so no case moves another: fixed items, `space-between`, items that grow, a wrapping
   container with both gaps, a column, an `inline-flex` container's max-content width, percentage gaps against
   a definite and an indefinite size, and two containers declaring the column gap under two names (§2.4's
   legacy `grid-column-gap` and the §2.2 `gap` shorthand), which the cascade orders as one property, two more
   declaring `gap` as a CSS-wide keyword under both names, and `CSS.supports` over those keywords. One of
   test_forced.c's exploring documents (its TF_DOCS table). Each row reports a box's border box and its offset
   in the viewport, WxH@X_Y, its width alone, or a declared `gap` read back; Chrome for Testing 155.0.8059.84
   gives every value expected. It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLEXGAP_H
#define ENGINE_HOST_FIXTURE_FLEXGAP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLEXGAP[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>flexgap</title><style>"
    "body { margin: 0; }"
    ".case { height: 100px; }"
    ".f { display: flex; width: 300px; column-gap: 10px; }"
    ".f > div, .i > div { width: 50px; height: 10px; flex-shrink: 0; }"
    "#c2 { justify-content: space-between; }"
    "#c3 > div { flex: 1 1 0; }"
    "#c4 { flex-wrap: wrap; row-gap: 6px; }"
    "#c4 > div { width: 100px; height: 20px; }"
    "#c5 { flex-direction: column; row-gap: 7px; }"
    ".i { display: inline-flex; column-gap: 12px; vertical-align: top; }"
    "#c7 { width: 400px; column-gap: 10%; flex-wrap: wrap; row-gap: 10%; }"
    "#c7 > div { width: 150px; }"
    "#c8 { column-gap: 10%; }"
    "</style></head><body>"
    "<div class=\"case\"><div id=\"c1\" class=\"f\"><div></div><div></div><div id=\"a3\"></div></div></div>"
    "<div class=\"case\"><div id=\"c2\" class=\"f\"><div></div><div id=\"b2\"></div><div id=\"b3\"></div></div></div>"
    "<div class=\"case\"><div id=\"c3\" class=\"f\"><div id=\"g1\"></div><div id=\"g2\"></div><div id=\"g3\"></div></div></div>"
    "<div class=\"case\"><div id=\"c4\" class=\"f\"><div></div><div></div><div></div><div></div><div id=\"w5\"></div></div></div>"
    "<div class=\"case\"><div id=\"c5\" class=\"f\"><div></div><div></div><div id=\"k3\"></div></div></div>"
    "<div class=\"case\"><div id=\"c6\" class=\"i\"><div></div><div></div><div></div></div></div>"
    "<div class=\"case\"><div id=\"c7\" class=\"f\"><div></div><div id=\"p2\"></div><div id=\"p3\"></div></div></div>"
    "<div class=\"case\"><div id=\"c9\" class=\"f\" style=\"gap:1px;grid-column-gap:15px\"><div></div><div></div><div id=\"r3\"></div></div></div>"
    "<div class=\"case\"><div id=\"c10\" class=\"f\" style=\"grid-column-gap:15px;gap:2px\"><div></div><div></div><div id=\"s3\"></div></div></div>"
    "<div class=\"case\"><div id=\"c8\" class=\"i\"><div></div><div id=\"q2\"></div></div></div>"
    "<div class=\"case\"><div id=\"c11\" class=\"f\" style=\"column-gap:20px;gap:initial\"><div></div><div></div><div id=\"u3\"></div></div></div>"
    "<div class=\"case\"><div id=\"c12\" class=\"f\" style=\"grid-gap:inherit\"><div></div><div></div><div id=\"v3\"></div></div></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "function W(i){return document.getElementById(i).getBoundingClientRect().width;}"
    "function X(i){return document.getElementById(i).getBoundingClientRect().left;}"
    "fetch('/api/flexgap?a3='+R('a3')+'&b2='+R('b2')+'&b3='+R('b3')+'&g1='+R('g1')+'&g2='+R('g2')+'&g3='+R('g3')+"
    "'&c4='+R('c4')+'&w5='+R('w5')+'&c5='+R('c5')+'&k3='+R('k3')+'&c6='+W('c6')+"
    "'&c7='+R('c7')+'&p2='+R('p2')+'&p3='+R('p3')+'&c8='+W('c8')+'&q2='+X('q2')+'&r3='+R('r3')+'&s3='+R('s3')+"
    "'&t9='+document.getElementById('c9').style.gridGap.replace(/ /g,'_')+'&t10='+document.getElementById('c10').style.gap+"
    "'&u3='+X('u3')+'&v3='+X('v3')+'&t11='+document.getElementById('c11').style.gap+'_'+"
    "document.getElementById('c11').style.columnGap+'&t12='+document.getElementById('c12').style.gap+'&w='+"
    "[CSS.supports('gap','initial'),CSS.supports('grid-gap','initial'),CSS.supports('gap','inherit'),"
    "CSS.supports('gap','unset'),CSS.supports('gap','revert'),CSS.supports('gap','initial 1px')].join('_'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
