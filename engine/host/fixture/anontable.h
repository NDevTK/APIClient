/* The anonymous table document (`anontable`): CSS 2.1 §17.2.1's third stage, "Generate missing parents", around
   misparented table parts. Two 'table-cell' boxes directly in a block, separated by a comment and white space
   the first stage removes, under an inherited `border-spacing`; two 'table-row' boxes in a block; and two in a
   block flex item. Each row reports a box's border box in the viewport, X_Y_W_H; Chrome for Testing
   155.0.8059.84 gives every value expected. One of test_forced.c's exploring documents (its TF_DOCS table). It
   ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ANONTABLE_H
#define ENGINE_HOST_FIXTURE_ANONTABLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ANONTABLE[] =
    "<!doctype html><html><body style=\"margin:0\"><div id=\"a\" style=\"width:300px;border-spacing:3px\""
    "><div id=\"p\" style=\"height:7px\"></div><div id=\"c1\" style=\"display:table-cell;padding:0;vertic"
    "al-align:top\"><div style=\"height:10px;width:30px\"></div></div>\n<!-- x --> <div id=\"c2\" style="
    "\"display:table-cell;padding:0;vertical-align:top\"><div style=\"height:20px;width:40px\"></div></di"
    "v><div id=\"q\" style=\"height:5px\"></div></div><div id=\"e\" style=\"width:200px\"><div id=\"r1\" "
    "style=\"display:table-row\"><div id=\"c4\" style=\"display:table-cell;width:60px\"><div style=\"heig"
    "ht:9px\"></div></div></div><div id=\"r2\" style=\"display:table-row\"><div id=\"c5\" style=\"display"
    ":table-cell\"><div style=\"height:11px;width:10px\"></div></div></div></div><div style=\"display:fle"
    "x\"><div id=\"fi\" style=\"width:150px\"><div id=\"r3\" style=\"display:table-row\"><div id=\"c6\" s"
    "tyle=\"display:table-cell;padding:0\"><div style=\"height:8px;width:20px\"></div></div></div><div id"
    "=\"r4\" style=\"display:table-row\"><div id=\"c7\" style=\"display:table-cell;padding:0\"><div style"
    "=\"height:6px;width:50px\"></div></div></div></div></div><div id=\"z\" style=\"height:4px\"></div><s"
    "cript>function R(k){var r=document.getElementById(k).getBoundingClientRect();return k+'='+r.left+'_'"
    "+r.top+'_'+r.width+'_'+r.height;}var Q=['a','p','c1','c2','q','e','r1','c4','r2','c5','fi','r3','c6'"
    ",'r4','c7','z'].map(R).join('&');fetch('/api/anontable?'+Q);</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
