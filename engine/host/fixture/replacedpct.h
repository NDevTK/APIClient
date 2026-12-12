/* Cyclic percentages on a replaced box's inline sizes (`replacedpct`): img elements inside shrink-to-fit
 * `inline-block` boxes, some `width: min-content`, with a percentage `width`, `min-width` or `max-width`.
 * css-sizing-3 §5.2.1 "Intrinsic Contributions of Percentage-Sized Boxes" treats a percentage `width` or
 * `max-width` as its initial value for the max-content contribution and resolves a `min-width` against zero;
 * for the min-content contribution Chrome compresses the content width to zero where §5.2.1 resolves the
 * percentage against zero (d, g, h, j and k tell the two apart). Each row is the box's border box width and the
 * img's, joined by `_`. Chrome for Testing 155.0.8059.84 (FONTCONFIG_FILE=paint6-chrome/fonts.conf) gives every
 * value expected; no row reads a font metric. One of test_forced.c's exploring documents (its TF_DOCS table); it
 * ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REPLACEDPCT_H
#define ENGINE_HOST_FIXTURE_REPLACEDPCT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REPLACEDPCT[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>replacedpct</title><style>body { margin: 0; } div { di"
    "splay: inline-block; vertical-align: top; } .m { width: min-content; } img { vertical-align: top; }</style></hea"
    "d><body><div id=\"a\"><img width=\"200\" height=\"100\" style=\"max-width:100%\"></div><div id=\"b\"><img width="
    "\"200\" height=\"100\" style=\"max-width:calc(50% + 30px)\"></div><div id=\"c\" class=\"m\"><img width=\"200\" h"
    "eight=\"100\" style=\"max-width:100%\"></div><div id=\"d\" class=\"m\"><img width=\"200\" height=\"100\" style="
    "\"max-width:calc(50% + 30px)\"></div><div id=\"e\"><img width=\"100\" height=\"100\" style=\"min-width:calc(10% "
    "+ 150px)\"></div><div id=\"f\" class=\"m\"><img width=\"100\" height=\"100\" style=\"min-width:calc(10% + 150px)"
    "\"></div><div id=\"g\" class=\"m\"><img height=\"100\" style=\"width:calc(50% + 30px)\"></div><div id=\"h\" clas"
    "s=\"m\"><img width=\"200\" height=\"100\" style=\"max-width:calc(50% + 30px);padding-left:5px;border:2px solid\""
    "></div><div id=\"i\" class=\"m\"><img width=\"200\" height=\"100\" style=\"max-width:50%;min-width:20px\"></div>"
    "<div id=\"j\" class=\"m\"><img width=\"200\" height=\"100\" style=\"max-width:calc(50% + 30px);box-sizing:border"
    "-box;padding-left:5px\"></div><div id=\"k\" class=\"m\"><img width=\"200\" height=\"100\" style=\"max-width:calc"
    "(0% + 30px)\"></div><script>var q=[];['a','b','c','d','e','f','g','h','i','j','k'].forEach(function(k){var d=doc"
    "ument.getElementById(k),i=d.firstChild;q.push(k+'='+d.getBoundingClientRect().width+'_'+i.getBoundingClientRect("
    ").width);});fetch('/api/replacedpct?'+q.join('&'));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
