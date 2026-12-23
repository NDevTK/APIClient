/* The multi-line column flex document (`colwrap`): css-flexbox-1 §9.9.2 "Flex Container Intrinsic Cross Sizes"
   gives a `flex-flow: column wrap` container a max-content inline size that sums the cross sizes of the lines its
   main size breaks the items into (§9.3's step 5), with the cross gap between lines. Cases: a definite height,
   an automatic height capped by `max-height`, gaps on both axes with a wider item, five items in three lines,
   `column-reverse`, padding and border, an item taller than the container, a container shorter than every item,
   a block-level container shrink-wrapped by a float, a `min-height` above the height, shrinkable items, and a
   border-box height with top padding. The `*2` rows are automatic heights under `max-height: 100px`, which
   Chrome makes the longest line (core/layout/flex_intrinsic_size.h): `min-height`, unequal items, a row gap, a
   tall item, a border-box padding, a block-level container, two lines of unequal length, `nowrap`, a margin,
   and a percentage maximum; and `q2`, an automatic height with none, which grid columns are sized by, whose items'
   heights turn on the width that is being measured. One of test_forced.c's exploring documents (its TF_DOCS table). Each row is a
   container's border box, WxH, with its offset in the viewport (@X_Y) for the width cases; Chrome for Testing
   155.0.8059.84 gives every value expected. No font metric is read.
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COLWRAP_H
#define ENGINE_HOST_FIXTURE_COLWRAP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COLWRAP[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>colwrap</title><style>"
    "body { margin: 0; }"
    ".c { height: 200px; }"
    ".f { display: inline-flex; flex-direction: column; flex-wrap: wrap; vertical-align: top; }"
    ".f > div, .j > div { width: 30px; height: 40px; flex-shrink: 0; }"
    ".j { display: flex; flex-flow: column wrap; height: 100px; }"
    ".q { display: inline-block; width: 50px; height: 9px; }"
    "</style></head><body>"
    "<div class=\"c\"><div id=\"a\" class=\"f\" style=\"height: 100px\"><div></div><div></div><div></div></div></div>"
    "<div class=\"c\"><div id=\"b\" class=\"f\" style=\"max-height: 100px\"><div></div><div></div><div></div></div>"
    "</div>"
    "<div class=\"c\"><div id=\"c\" class=\"f\" style=\"height: 100px; column-gap: 7px; row-gap: 3px\"><div></div>"
    "<div></div><div style=\"width: 50px\"></div></div></div>"
    "<div class=\"c\"><div id=\"d\" class=\"f\" style=\"height: 100px\"><div style=\"width: 50px\"></div><div></div>"
    "<div></div><div></div><div></div></div></div>"
    "<div class=\"c\"><div id=\"e\" class=\"f\" style=\"height: 100px; flex-direction: column-reverse\"><div></div>"
    "<div></div><div></div></div></div>"
    "<div class=\"c\"><div id=\"g\" class=\"f\" style=\"height: 100px; padding: 0 5px; border: 1px solid\"><div></div>"
    "<div></div><div></div></div></div>"
    "<div class=\"c\"><div id=\"h\" class=\"f\" style=\"height: 100px\"><div style=\"height: 120px\"></div><div></div>"
    "</div></div>"
    "<div class=\"c\"><div id=\"i\" class=\"f\" style=\"height: 30px\"><div></div><div></div></div></div>"
    "<div class=\"c\"><div style=\"float: left\"><div id=\"j\" class=\"j\"><div></div><div></div><div></div></div>"
    "</div></div>"
    "<div class=\"c\"><div id=\"l\" class=\"f\" style=\"height: 100px; min-height: 120px\"><div></div><div></div>"
    "<div></div></div></div>"
    "<div class=\"c\"><div id=\"m\" class=\"f\" style=\"height: 100px\"><div style=\"flex-shrink: 1\"></div>"
    "<div style=\"flex-shrink: 1\"></div><div style=\"flex-shrink: 1\"></div></div></div>"
    "<div class=\"c\"><div id=\"n\" class=\"f\" style=\"height: 100px; box-sizing: border-box; padding-top: 20px\">"
    "<div></div><div></div><div></div></div></div>"
    "<div class=\"c\"><div id=\"c2\" class=\"f\" style=\"max-height: 100px; min-height: 90px\"><div></div>"
    "<div></div><div></div></div></div>"
    "<div class=\"c\"><div id=\"d2\" class=\"f\" style=\"max-height: 100px\"><div></div>"
    "<div style=\"height: 50px\"></div><div style=\"height: 30px\"></div></div></div>"
    "<div class=\"c\"><div id=\"e2\" class=\"f\" style=\"max-height: 100px; row-gap: 5px\"><div></div><div></div>"
    "<div></div></div></div>"
    "<div class=\"c\"><div id=\"g2\" class=\"f\" style=\"max-height: 100px\"><div style=\"height: 120px\"></div>"
    "<div></div></div></div>"
    "<div class=\"c\"><div id=\"h2\" class=\"f\" style=\"max-height: 100px; box-sizing: border-box; "
    "padding: 10px 0\"><div></div><div></div><div></div></div></div>"
    "<div class=\"c\"><div id=\"i2\" class=\"j\" style=\"height: auto; max-height: 100px; width: 200px\"><div></div>"
    "<div></div><div></div></div></div>"
    "<div class=\"c\"><div id=\"k2\" class=\"f\" style=\"max-height: 100px\"><div style=\"height: 60px\"></div>"
    "<div style=\"height: 20px\"></div><div style=\"height: 50px\"></div><div style=\"height: 45px\"></div></div></div>"
    "<div class=\"c\"><div id=\"n2\" class=\"f\" style=\"max-height: 100px; flex-wrap: nowrap\"><div></div>"
    "<div></div><div></div></div></div>"
    "<div class=\"c\"><div id=\"o2\" class=\"f\" style=\"max-height: 100px\"><div style=\"margin-bottom: 10px\">"
    "</div><div></div><div></div></div></div>"
    "<div class=\"c\"><div style=\"height: 150px\"><div id=\"p2\" class=\"f\" style=\"max-height: 100%\"><div></div>"
    "<div></div><div></div></div></div></div>"
    "<div class=\"c\" style=\"display: grid; justify-items: start; width: 300px\"><div><div id=\"q2\" "
    "style=\"display: flex; flex-flow: column wrap; gap: 3px\"><p style=\"margin: 0\"><a style=\"display: block; line-height: 0\">"
    "<i class=\"q\"></i><i class=\"q\"></i></a></p><p style=\"margin: 0; line-height: 0\"><i class=\"q\"></i></p></div></div></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "function S(i){var r=document.getElementById(i).getBoundingClientRect();return r.width+'x'+r.height;}"
    "var q=[];['a','b','c','d','e','g','h','i','j','l','m','n'].forEach(function(k){q.push(k+'='+R(k));});"
    "['c2','d2','e2','g2','h2','i2','k2','n2','o2','p2','q2'].forEach(function(k){q.push(k+'='+S(k));});"
    "fetch('/api/colwrap?'+q.join('&'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
