/* An inline box that is positioned or forms a stacking context, painted whole at its own layer (CSS 2.1 §E.2 "Painting order"
 * steps 6 and 8, css-color-4 §3.3 "Transparency: the opacity property"): its background, its text and what is inside it, once,
 * over or under its siblings by stack level, on one line, over a break, in a flex item, a table cell, a scrolled box and
 * another such box. Each row is the painted colours at the centres of the characters of two lines, in fifths of a channel, in
 * Chrome 159.0.8154.112.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_INLINECONTEXT_H
#define ENGINE_HOST_FIXTURE_INLINECONTEXT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INLINECONTEXT[] =
    "<!doctype html><html><head><style>body{margin:0;background:#fff}.c{background:#fff;position:absolute;width:90px;height"
    ":50px;font:20px/24px \"DejaVu Sans Mono\";color:red;overflow:hidden}.o{opacity:0}.h{opacity:.5}.r{position:relative}.z"
    "{z-index:1}.y{background:#ff0;padding:0 6px}.a{position:absolute;left:0;top:0;width:60px;height:24px;background:#00f}."
    "n{z-index:-1}.g{background:#0c0}.b{color:#000}.ib{display:inline-block;width:12px;height:12px;background:#0cf}</style>"
    "</head><body>"
    "<script>"
    "var B='\\u2588',C=['<span class=o>'+B+B+'</span>'+B,'<span class=h>'+B+B+'</span>'+B,'<span class=\"r y\">'+B+'</span>"
    "'+B,'<span class=\"r z\">'+B+B+'</span><i class=a></i>','<span class=\"r\">'+B+B+'</span><i class=a></i>','<div class="
    "g><span class=\"r n\">'+B+B+'</span></div>','<span class=h>'+B+'<b class=r>'+B+'</b></span><span class=b>'+B+'</span>'"
    ",'<span class=\"r y\">'+B+'<div class=b>'+B+B+'</div>'+B+'</span>','<p style=\"margin:0;display:inline-block\">'+B+'<s"
    "pan class=\"r y b\">'+B+'</span></p>','<div style=\"display:flex\">'+B+'<div><span class=\"r y b\">'+B+'</span></div><"
    "/div>','<div>'+B+'<div>'+B+'</div><span class=\"r y b\">'+B+'</span></div>','<span class=\"r y\"><u class=ib></u>'+B+'"
    "</span>','<span class=h><u class=ib></u>'+B+'</span>','<div style=\"height:24px;overflow:hidden\" class=s>'+B+'<br><sp"
    "an class=\"y b\">'+B+'</span></div>','<div style=\"height:24px;overflow:hidden\" class=s>'+B+'<br><span class=\"r y b"
    "\">'+B+'</span></div>','<span class=\"r y\">'+B+'<span class=\"r y b\" style=\"background:#0f0\">'+B+'</span></span>',"
    "'<span class=\"r y\">'+B+'<span class=\"r b n\">'+B+'</span></span>','<span style=\"filter:opacity(0)\">'+B+'</span>'+"
    "B,'<span class=o><span class=\"r z\">'+B+'</span></span>'+B,'<table cellspacing=0 cellpadding=0><tr><td>'+B+'<span cla"
    "ss=\"r y b\">'+B+'</span></table>','<span class=r style=\"left:12px\">'+B+'</span>','<span class=\"h y\">'+B+'</span>'"
    ",'<em style=\"display:contents\" class=o>'+B+'</em>','<span class=h style=\"text-decoration:underline\">'+B+'</span>',"
    "'<span class=\"r y\" style=\"visibility:hidden\">'+B+'<b style=\"visibility:visible\">'+B+'</b></span>'];C.forEach(fun"
    "ction(s,i){document.write('<div class=c style=\"left:'+(i%10*100)+'px;top:'+(i/10|0)*60+'px\">'+s+'</div>')});document"
    ".querySelectorAll('.s').forEach(function(e){e.scrollTop=24});requestAnimationFrame(function(){setTimeout(function(){C."
    "forEach(function(s,i){var o=[];for(var y=12;y<48;y+=24)for(var x=3;x<60;x+=6){var v=paintedFramePixel(i%10*100+x,(i/10"
    "|0)*60+y);o.push(v==null?'?':[0,2,4].map(function(k){return Math.round(parseInt(v.substr(k,2),16)/51).toString(16)}).j"
    "oin(''))}fetch('/api/ictx/'+i+'?v='+o.join('.'))})},0)});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
