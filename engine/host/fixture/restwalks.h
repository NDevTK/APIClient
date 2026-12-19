/* The resting walks document (`restwalks`): flex, float and grid walks over children whose ::before and ::after
   boxes (`content: ""`) and own styles are first read inside the walk, laid out by the rendering update's resting
   drive before any script reads a box. A walk that reads a child's style or generated box without asking it first
   reaches css_style_declaration.c's DFAIL for a style built whole under a resting drive; a read that opens a drive
   under the resting job reaches layout_job.c's. Scripts read, under their own resting drives: a just-inserted
   replaced flex item's rect (its transform's reference box is its used width); a scrollWidth over a just-inserted
   subtree of a flow root, which no outer float search enters, folding the children of a flow root of declared
   size; a size-contained grid's rect, its tracks sized as if empty; and the offsetHeight of an item of an
   absolutely positioned grid, whose static position walks its container's content through a broken inline box.
   A nested flex item's intrinsic walk reads a text sequence past its next sibling. The rows are read two frames
   later, when the layout is clean. Each row is a border box in the viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84
   (FONTCONFIG_FILE the paint6 profile) gives every value expected. One of test_forced.c's exploring documents
   (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_RESTWALKS_H
#define ENGINE_HOST_FIXTURE_RESTWALKS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_RESTWALKS[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>restwalks</title><style>"
    "body { margin: 0; } .g::before, .g::after { content: \"\"; display: block; width: 10px; height: 5px; }"
    ".r { display: flex; align-items: flex-start; } .c { display: flex; flex-direction: column; }"
    ".l { float: left; width: 20px; height: 7px; } .b { height: 3px; } .w { display: grid; }"
    "</style></head><body>"
    "<div class=\"r\" id=\"R\"><div class=\"g\" id=\"r1\"></div><div class=\"g\" id=\"r2\"><div class=\"b g\"></div>"
    "</div></div>"
    "<div class=\"r\"><div class=\"c g\" id=\"C\"><div class=\"g\" id=\"c1\"></div><div class=\"g\"></div></div></div>"
    "<div class=\"r\"><div id=\"F\"><div class=\"l g\"></div><div class=\"g\"></div><div class=\"b g\" id=\"f1\"></div>"
    "</div></div>"
    "<div class=\"r\" style=\"align-items: baseline\"><div class=\"w g\" id=\"W\"><div class=\"g\"></div></div>"
    "<div id=\"w1\" style=\"height: 4px; width: 4px\"></div></div>"
    "<div class=\"r\" id=\"SC\" style=\"width: 30px; height: 6px\"></div><script>"
    "document.getElementById('SC').innerHTML='<svg id=\"S\" style=\"display: block; transform: translateX(50%)\" "
    "width=\"8\" height=\"6\"></svg>';var sr=document.getElementById('S').getBoundingClientRect();"
    "sr=sr.width+'x'+sr.height+'@'+sr.left+'_'+sr.top;</script>"
    "<div class=\"r\"><div class=\"r\" id=\"N\"> <b style=\"display: none\"></b> <span id=\"n1\" "
    "style=\"width: 6px; height: 3px\"></span></div></div>"
    "<div id=\"A\" style=\"display: flow-root; width: 20px; height: 4px\"></div>"
    "<script>var a=document.getElementById('A');"
    "a.innerHTML='<div style=\"display: flow-root; width: 30px; height: 2px\"><div class=\"g\"></div>"
    "<div class=\"g\"></div></div>';"
    "var sw=a.scrollWidth;</script>"
    "<div id=\"G\" style=\"float: left; display: grid; contain: size\"><div class=\"g\"></div></div>"
    "<script>var gr=document.getElementById('G').getBoundingClientRect();"
    "gr=gr.width+'x'+gr.height+'@'+gr.left+'_'+gr.top;</script><div style=\"clear: both\"></div>"
    "<div id=\"P\" style=\"display: flow-root; position: relative\"></div><script>"
    "var p=document.getElementById('P');p.innerHTML='<i class=\"g\"><b><u class=\"g\"></u></b></i>"
    "<div class=\"g\"></div><div id=\"Q\" "
    "style=\"position: absolute; display: grid; width: 4px; height: 2px\"><div id=\"q1\"></div></div>';"
    "var qh=document.getElementById('q1').offsetHeight;var qt=document.getElementById('Q').offsetTop;</script>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "requestAnimationFrame(function(){requestAnimationFrame(function(){var q=[];"
    "['R','r1','r2','C','c1','F','f1','W','w1','S','N','n1','A','P','Q'].forEach(function(k){q.push(k+'='+R(k));});"
    "q.push('sw='+sw);q.push('sr='+sr);q.push('gr='+gr);q.push('qt='+qt);q.push('qh='+qh);"
    "fetch('/api/restwalks?'+q.join('&'));});});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
