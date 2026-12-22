/* The use element's shadow tree document (SVG 2 §5.5.1 The use-element shadow tree): what a referenced element inherits from
   the use element it is shown through. Each row of squares is one case, sampled in the middle, and each colour is
   Chrome 159.0.8154.112's for this page's own bytes.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SVGUSE_H
#define ENGINE_HOST_FIXTURE_SVGUSE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SVGUSE[] =
    "<!doctype html><html><style>body{margin:0;color:#010203}svg.c{position:absolute;width:20px;height:20px}"
    ".k{fill:currentColor}.sheet path{fill:#0f0f0f}.r2 rect{fill:#ff0001}#own{fill:#0000fe}</style><body>"
    "<svg width=0 height=0 style='position:absolute;color:#aabbcc' fill='#111111' class=sheet><defs>"
    "<symbol id=s viewBox='0 0 10 10'><rect width=10 height=10 /></symbol>"
    "<symbol id=k viewBox='0 0 10 10'><g class=k><rect width=10 height=10 /></g></symbol>"
    "<symbol id=o viewBox='0 0 10 10'><rect id=own width=10 height=10 /></symbol>"
    "<symbol id=p viewBox='0 0 10 10'><path d='M0 0H10V10H0Z'/></symbol>"
    "<symbol id=e viewBox='0 0 10 10'><g fill='#00f0f0'><rect width=10 height=10 style='fill:inherit' /></g></symbol>"
    "<symbol id=t viewBox='0 0 10 10'><rect width=10 height=10 stroke-width=6 /></symbol>"
    "<rect id=b width=20 height=20 /><g id=n><use href='#b'/></g><g id=n2 fill='#123456'><use href='#b'/></g>"
    "<symbol id=v viewBox='0 0 10 10'><rect width=10 height=10 style='visibility:inherit' /></symbol></defs></svg>"
    "<script>"
    "var C=['<use href=#s />','<use href=#s fill=\"#abcdef\" />','<use href=#k color=\"#fedcba\" />','<use href=#k />',"
    "'<use href=#o fill=red />','<use href=#p fill=red />','<use href=#e fill=red />','<use href=#b fill=\"#0a0b0c\" />',"
    "'<use href=#n fill=\"#0c0b0a\" />','<use href=#n2 fill=red />','<g fill=\"#445566\"><use href=#s /></g>',"
    "'<use href=#s class=\"r2\" />','<use href=#t fill=\"#00ff00\" stroke=\"#777777\" x=5 y=5 width=10 height=10 />',"
    "'<use href=#v visibility=hidden fill=red />','<use href=#s fill-opacity=0 />'],"
    "h=C.map(function(c,i){return '<svg class=c style=\"left:'+i*24+'px;top:0;color:#334455\">'+c.replace(/href=(#\\w+)/,'href=\"$1\"')"
    "+'</svg>'}).join('');"
    "document.body.insertAdjacentHTML('beforeend','<div style=\"position:absolute;left:0;top:0;width:600px;height:20px;background:#fff\">'"
    "+h+'</div>');"
    "requestAnimationFrame(function(){setTimeout(function(){fetch('/api/svguse?v='+C.map(function(c,i){"
    "return paintedFramePixel(i*24+10,10)}).join('_'))},0)});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
