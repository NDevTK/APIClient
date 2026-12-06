/* The float keyword document (`floatkeywords`): Chrome 155's `float` is `left | right | none | inline-start |
 * inline-end` and its `clear` those and `both`; css-page-floats' other values (`block-start`, `snap-block()`, `top`,
 * `block-end`, `both-inline`) are refused, so the declaration is dropped and the box is laid out as if it were
 * absent. Each row is the computed `float` and `clear`, the inline style's two (`-` when dropped) and the box's
 * left and top, joined by `_`. Chrome for Testing 155.0.8059.84 (FONTCONFIG_FILE=paint6-chrome/fonts.conf) gives
 * every value expected; no row reads a font. One of test_forced.c's exploring documents (its TF_DOCS table); it
 * ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLOATKEYWORDS_H
#define ENGINE_HOST_FIXTURE_FLOATKEYWORDS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLOATKEYWORDS[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>floatkeywords</title>"
    "<style>body { margin: 0; } i { display: block; width: 20px; height: 10px; }</style>"
    "</head><body>"
    "<div style=\"width:200px\"><i id=\"a\" style=\"float:block-start\"></i><i id=\"b\" style=\"float:snap-block(10"
    "px)\"></i><i id=\"c\" style=\"float:top\"></i><i id=\"e\" style=\"clear:block-end\"></i><i id=\"f\" style=\"cl"
    "ear:both-inline\"></i><i id=\"g\" style=\"clear:inline-start\"></i><i id=\"h\" style=\"clear:INLINE-END\"></i>"
    "</div>"
    "<script>"
    "var q=[];['a','b','c','e','f','g','h'].forEach(function(k){var el=document.getElementById(k),cs=getComputedSty"
    "le(el),r=el.getBoundingClientRect();"
    "q.push(k+'='+cs.cssFloat+'_'+cs.clear+'_'+(el.style.cssFloat||'-')+'_'+(el.style.clear||'-')+'_'+r.left+'_'+r."
    "top);});"
    "fetch('/api/floatkeywords?'+q.join('&'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
