/* THE FLEX ITEM BASELINE DOCUMENT (`flexitembase`): css-flexbox-1 §9.4 step 8.1 over a baseline-sharing group whose
   first member is itself a flex container, figma's `align-items: baseline` row around a `display: flex` button
   group. In each container `#n` is a flex container 7px of padding over a 20px line box, whose baseline
   css-align-3 §9.1 takes from css-flexbox-1 §8.5 (its startmost item's first line box), and `#b` a block 15px of
   padding over the same line box. The group's baselines align, so `#n` stands 8px below `#b` and the line is
   35px: `#c1` single-line, `#c2` multi-line (`flex-wrap: wrap`, figma's). Both items keep their hypothetical
   cross sizes (§9.4 step 11's second arm), which read nothing of the container's content-based height.
   The numbers are the spec's arithmetic, unmeasured in a browser. It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLEXITEMBASE_H
#define ENGINE_HOST_FIXTURE_FLEXITEMBASE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define FIB_ROW(c, n, b, style) \
    "<div id=" c " style=\"display:flex;align-items:baseline;width:300px;" style "\">" \
    "<div id=" n " style=\"display:flex;align-items:center;padding-top:7px\"><span>abc</span></div>" \
    "<div id=" b " style=\"padding-top:15px\">xy</div>" \
    "</div>"

static const char HTML_FLEXITEMBASE[] =
    "<!doctype html><html><body style=\"margin:0;font-size:20px;line-height:20px\">"
    FIB_ROW("c1", "n1", "b1", "")
    FIB_ROW("c2", "n2", "b2", "flex-wrap:wrap")
    "<script>"
    "function R(i){return document.getElementById(i).getBoundingClientRect();}"
    "function T(i,c){return Math.round(R(i).top-R(c).top);}"
    "fetch('/api/flexitembase?n1='+T('n1','c1')+'&b1='+T('b1','c1')+'&h1='+Math.round(R('c1').height)"
    "+'&n2='+T('n2','c2')+'&b2='+T('b2','c2')+'&h2='+Math.round(R('c2').height));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#undef FIB_ROW

#endif
