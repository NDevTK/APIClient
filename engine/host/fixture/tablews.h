/* The table white space document (`tablews`): Chrome's rule for white space in a table part, which CSS 2.1
   §17.2.1's first stage and css-tables-3 §2.2.1 state otherwise. A Text node of white space alone between two
   spans in a row, a table and a row group (`n1`-`n3`), under `pre` in a row (`q1`), first in a row under `pre`
   (`q2`) and spliced into a row by a `display: contents` span (`q3`) generates no box, while text ending in a
   space keeps it (`n4`); a generated `content: " "` under `pre` beside a cell (`g1`) and between two cells
   (`g4`) is a box, and a `pre` space between two cells in a block splits their anonymous table (`w1`). Each row
   reports a box's border box in the viewport, X_Y_W_H; Chrome for Testing 155.0.8059.84 (paint6 profile) gives
   every value expected. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TABLEWS_H
#define ENGINE_HOST_FIXTURE_TABLEWS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TABLEWS[] =
    "<!doctype html><html><head><style>\nbody{margin:0;font:10px/20px sans-serif}\n.t{display:table;borde"
    "r-spacing:0}\n.r{display:table-row}\n.c{display:table-cell;padding:0}\n.g{display:table-row-group}\n"
    ".p{white-space:pre}\n.ct{display:contents}\n.bc::before{content:\" \";display:contents}\n</style></h"
    "ead><body>\n<div id=\"n1\" class=\"t\"><div class=\"r\"><span>a</span> <span>b</span></div></div>\n<"
    "div id=\"n2\" class=\"t\"><span>a</span> <span>b</span></div>\n<div id=\"n3\" class=\"t\"><div class"
    "=\"g\"><span>a</span> <span>b</span></div></div>\n<div id=\"n4\" class=\"t\"><div class=\"r\">a <spa"
    "n>b</span></div></div>\n<div id=\"q1\" class=\"t\"><div class=\"r p\"><span>a</span> <span>b</span><"
    "/div></div>\n<div id=\"q2\" class=\"t\"><div class=\"r p\"> <span>a</span></div></div>\n<div id=\"q3"
    "\" class=\"t\"><div class=\"r p\"><span class=\"ct\"> </span><span>a</span></div></div>\n<div id=\"g"
    "1\" class=\"t\"><div class=\"r p bc\"><div class=\"c\">x</div></div></div>\n<div id=\"g4\" class=\"t"
    "\"><div class=\"r p\"><div class=\"c\">x</div><span class=\"ct bc\"></span><div class=\"c\">y</div><"
    "/div></div>\n<div id=\"w1\" class=\"p\" style=\"width:300px\"><div class=\"c\">x</div> <div class=\""
    "c\">y</div></div>\n<div id=\"z\" style=\"height:4px\"></div>\n<script>function R(k){var r=document.g"
    "etElementById(k).getBoundingClientRect();return k+'='+r.left+'_'+r.top+'_'+r.width+'_'+r.height;}\nv"
    "ar Q=['n1','n2','n3','n4','q1','q2','q3','g1','g4','w1','z'].map(R).join('&');fetch('/api/tablews?'+"
    "Q);</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
