/* What getComputedStyle answers for the four margins of boxes that are over-constrained, floated, positioned and a flex item (CSSOM
   §9 "Resolved Values"): a margin that is not `auto` is itself. Chrome 159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_RESOLVEDMARGIN_H
#define ENGINE_HOST_FIXTURE_RESOLVEDMARGIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_RESOLVEDMARGIN[] =
    "<!doctype html><html><head></head><body style=\"width:300px;margin:0;position:relative\"><style>p{margin:0;width:40px;"
    "height:9px}</style><p id=a></p><p id=b style=\"margin:0 10%\"></p><p id=c style=\"margin-right:auto\"></p><p id=d styl"
    "e=\"margin:0 auto\"></p><div style=\"direction:rtl\"><p id=e style=\"margin:0 5px\"></p></div><p id=f style=\"position"
    ":absolute;left:0;right:0;margin-left:5px\"></p><p id=g style=\"float:left;margin:1px 2%\"></p><p id=h style=\"position"
    ":absolute;left:0;right:0;margin:auto\"></p><div style=\"display:flex;clear:left\"><p id=i style=\"margin-left:auto\"><"
    "/p></div><p id=j style=\"width:auto;margin:3px calc(10% + 2px)\"></p>"
    "<script>"
    "for(const e of document.querySelectorAll('p')){const s=getComputedStyle(e);fetch('/api/mar/'+e.id+'?v='+encodeURICompo"
    "nent([s.marginTop,s.marginRight,s.marginBottom,s.marginLeft]))}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
