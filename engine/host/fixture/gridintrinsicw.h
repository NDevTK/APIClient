/* The intrinsic grid width document (`gridintrinsicw`): a block-level grid container whose `width` is one of
   css-sizing-3 §3.2's intrinsic keywords, sized by css-grid-1 §5.2 "Sizing Grid Containers"' track sums, with
   `auto` margins that css-sizing-3's sizes leave to CSS 2.1 §10.3.3. An empty grid, explicit columns with a
   gap, auto-placed items under `min-content`, and `fit-content` with more columns than items. One of
   test_forced.c's exploring documents (its TF_DOCS table). Each row reports a box's border box and its offset
   in the viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value expected. It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GRIDINTRINSICW_H
#define ENGINE_HOST_FIXTURE_GRIDINTRINSICW_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDINTRINSICW[] =
    "<!doctype html><html><body style=\"margin:0\">"
    "<div id=g1 style=\"display:grid;width:max-content\"></div>"
    "<div id=g2 style=\"display:grid;width:max-content;grid-template-columns:100px 40px;column-gap:5px;"
    "margin-left:auto\"><div style=\"height:7px\"></div></div>"
    "<div id=g3 style=\"display:grid;width:min-content;margin:0 auto\"><div style=\"width:33px;height:3px\"></div>"
    "<div style=\"width:12px;height:2px\"></div></div>"
    "<div id=g4 style=\"display:grid;width:fit-content;grid-template-columns:repeat(3,auto)\">"
    "<div style=\"width:20px;height:3px\"></div><div style=\"width:30px;height:3px\"></div></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "fetch('/api/gridintrinsicw?g1='+R('g1')+'&g2='+R('g2')+'&g3='+R('g3')+'&g4='+R('g4'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
