/* The column flex item as a containing block (`flexcolcb`): a `column` container's item's `auto` width is
 * css-flexbox-1 §9.4 step 11's cross size, either the line's (stretched, `e` single-line and `f`/`g` multi-line
 * with `align-content: normal` stretching the lines) or step 7's fit-content hypothetical cross size (`flex-start`,
 * `center`, an `auto` margin, and `k`/`l` multi-line), and a block child's `width: 50%` resolves against it. Each
 * row reads the child's clientWidth first, so the item's width is read before any other layout of it, then the
 * child's border box width and left and the item's, joined by `_`. Chrome for Testing 155.0.8059.84
 * (FONTCONFIG_FILE=paint6-chrome/fonts.conf) gives every value expected; no row reads a font metric. One of
 * test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLEXCOLCB_H
#define ENGINE_HOST_FIXTURE_FLEXCOLCB_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLEXCOLCB[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>flexcolcb</title><style>body { margin: 0; } .c { displ"
    "ay: flex; flex-direction: column; width: 300px; } h2 { margin: 0; } i { display: inline-block; height: 10px; } b"
    " { display: block; width: 50%; height: 5px; }</style></head><body><div class=\"c\" style=\"align-items:flex-star"
    "t\"><h2 id=\"a\"><i style=\"width:80px\"></i><i style=\"width:60px\"></i><b></b></h2></div><div class=\"c\" styl"
    "e=\"width:100px;align-items:flex-start\"><h2 id=\"b\"><i style=\"width:80px\"></i><i style=\"width:60px\"></i><b"
    "></b></h2></div><div class=\"c\"><h2 id=\"c\" style=\"align-self:center\"><i style=\"width:80px\"></i><i style="
    "\"width:60px\"></i><b></b></h2></div><div class=\"c\"><h2 id=\"d\" style=\"margin-left:auto\"><i style=\"width:8"
    "0px\"></i><i style=\"width:60px\"></i><b></b></h2></div><div class=\"c\"><h2 id=\"e\"><i style=\"width:80px\"></"
    "i><i style=\"width:60px\"></i><b></b></h2></div><div class=\"c\" style=\"flex-wrap:wrap;height:40px\"><h2 id=\"f"
    "\" style=\"height:30px\"><i style=\"width:80px\"></i><b></b></h2><h2 id=\"g\" style=\"height:30px\"><i style=\"w"
    "idth:120px\"></i><b></b></h2></div><div class=\"c\" style=\"flex-wrap:wrap;height:40px;align-items:flex-start\">"
    "<h2 id=\"k\" style=\"height:30px\"><i style=\"width:80px\"></i><b></b></h2><h2 id=\"l\" style=\"height:30px\"><i"
    " style=\"width:120px\"></i><b></b></h2></div><script>var q=[];['a','b','c','d','e','f','g','k','l'].forEach(func"
    "tion(k){var h=document.getElementById(k),b=h.lastChild,w=b.clientWidth,r=b.getBoundingClientRect(),s=h.getBoundi"
    "ngClientRect();q.push(k+'='+w+'_'+r.width+'_'+r.left+'_'+s.width+'_'+s.left);});fetch('/api/flexcolcb?'+q.join('"
    "&'));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
