/* A face's x-height (`xheight`): `ex` in four faces, one of which has no 'OS/2'.sxHeight, and in a media query, and the boxes
 * that `vertical-align: middle` puts half of it over the baseline. Chrome 159.0.8154.112's.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_XHEIGHT_H
#define ENGINE_HOST_FIXTURE_XHEIGHT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_XHEIGHT[] =
    "<!doctype html><html><head><style>body{margin:0}</style></head><body><script>['Liberation Sans','Liberation Serif','"
    "DejaVu Sans Mono','Noto Sans CJK JP'].forEach(function(f,k){var d=document.createElement('div');d.style.cssText='wid"
    "th:200px;font:20px/40px \"'+f+'\"';d.innerHTML='<p style=\"height:100ex;margin:0\"></p><p style=\"margin:0\"><img st"
    "yle=\"vertical-align:middle;width:20px;height:20px\">x</p><p style=\"margin:0;font-size:32px\"><b style=\"display:in"
    "line-block;vertical-align:middle;width:20px;height:60px\"></b>x</p>';document.body.appendChild(d);var p=d.children;f"
    "etch('/api/xheight/'+'abcd'[k]+'?v='+encodeURIComponent([getComputedStyle(p[0]).height,p[1].firstChild.getBoundingCl"
    "ientRect().top-p[1].getBoundingClientRect().top,p[2].firstChild.getBoundingClientRect().top-p[2].getBoundingClientRe"
    "ct().top,p[2].getBoundingClientRect().height].map(function(v){return Math.round(parseFloat(v)*10)/10}).join(' ')));d"
    ".remove()});fetch('/api/xheight/m?v='+[matchMedia('(min-width:175ex)').matches,matchMedia('(min-width:174ex)').match"
    "es]);</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
