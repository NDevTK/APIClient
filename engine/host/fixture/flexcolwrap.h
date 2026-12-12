/* The stretched item of a multi-line column flex container as a containing block (`flexcolwrap`): two `auto`-width
 * <h2> items stretched over the two lines of a `column wrap` container that `align-content: normal` stretches,
 * each with a block child of `width: 50%`. css-flexbox-1 §9.2 "Line Length Determination" step 3, item E, lays an
 * item out for its flex base size with "fit-content as the flex item's cross size" where "a cross size is needed
 * to determine the main size ... and the flex item's cross size is auto and not definite", which a stretched
 * item's is on more than one line (§9.8 "Definite and Indefinite Sizes" makes it definite only in a single-line
 * container); step 11 relays it out at its line's cross size afterwards. This engine has no flex-lines sizing
 * context in which an item's cross size answers fit-content while the lines are built, so the measurement reads
 * step 11's line size and core/layout/flex_line.c refuses the lines' re-entry: this document aborts there until
 * that context is built. Each row is the child's clientWidth, its border box width and left and the item's,
 * joined by `_`. Chrome for Testing 155.0.8059.84 (FONTCONFIG_FILE=paint6-chrome/fonts.conf) gives every value
 * expected; no row reads a font metric. One of test_forced.c's exploring documents (its TF_DOCS table); it ends
 * with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLEXCOLWRAP_H
#define ENGINE_HOST_FIXTURE_FLEXCOLWRAP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLEXCOLWRAP[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>flexcolwrap</title><style>body { margin: 0; } .c { dis"
    "play: flex; flex-direction: column; width: 300px; } h2 { margin: 0; } i { display: inline-block; height: 10px; }"
    " b { display: block; width: 50%; height: 5px; }</style></head><body><div class=\"c\" style=\"flex-wrap:wrap;heig"
    "ht:40px\"><h2 id=\"f\" style=\"height:30px\"><i style=\"width:80px\"></i><b></b></h2><h2 id=\"g\" style=\"height"
    ":30px\"><i style=\"width:120px\"></i><b></b></h2></div><script>var q=[];['f','g'].forEach(function(k){var h=docu"
    "ment.getElementById(k),b=h.lastChild,w=b.clientWidth,r=b.getBoundingClientRect(),s=h.getBoundingClientRect();q.p"
    "ush(k+'='+w+'_'+r.width+'_'+r.left+'_'+s.width+'_'+s.left);});fetch('/api/flexcolwrap?'+q.join('&'));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
