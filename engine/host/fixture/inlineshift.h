/* A relatively positioned inline box (CSS 2.2 §9.4.3 "Relative positioning"): the client rectangles, the text's and the offsets
 * of seven such boxes and of what is inside them, a normalized `sup` and `sub`, a nested pair, one broken by a block, the
 * containing block of an absolutely positioned box, percentages and an image among them; one as a script moves
 * it, with the scrolling area around it; and the painted pixels of five, in Chrome 159.0.8154.112.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_INLINESHIFT_H
#define ENGINE_HOST_FIXTURE_INLINESHIFT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INLINESHIFT[] =
    "<!doctype html><html><head><style>body{margin:0}.c{position:absolute;left:0;width:300px;height:60px;background:#fff;co"
    "lor:red;font:20px/24px \"DejaVu Sans Mono\"}sub,sup{font-size:75%;line-height:0;position:relative;vertical-align:basel"
    "ine}sup{top:-.5em}sub{bottom:-.25em}.r{position:relative}</style></head><body>"
    "<script>"
    "var B='\\u2588',n=0,C=['ab<span class=r style=\"left:12px;top:3px;background:#ff0\">cd<b>e</b><i class=r style=\"left:"
    "10px\">f</i><u style=\"display:inline-block;width:5px;height:5px\"></u></span>gh','x<sup>2</sup>y<sub>3</sub>z','<span"
    " class=r style=\"right:-20px\"><a class=r style=\"top:5px\">'+B+'</a></span>'+B,'<span class=r style=\"top:4px\">'+B+'"
    "<div>'+B+'</div>'+B+'</span>','<span class=r style=\"left:10px\"><em style=\"position:absolute;left:2px;top:3px;width:"
    "5px;height:6px\"></em>'+B+'</span>','<span class=r style=\"left:10%;top:10%\">'+B+'</span>','<span class=r style=\"lef"
    "t:12px\"><img width=10 height=10 class=r style=\"top:2px\">'+B+'</span>'];function R(e){var r=e.getBoundingClientRect("
    ");return [r.x,r.y-60*n,r.width,r.height].map(function(v){return Math.round(v*100)/100}).join()}C.forEach(function(s,i)"
    "{n=i;var d=document.createElement('div');d.className='c';d.style.top=60*i+'px';d.innerHTML=s;document.body.appendChild"
    "(d);fetch('/api/ish/r'+i+'?v='+encodeURIComponent([].map.call(d.querySelectorAll('*'),function(e){var g=document.creat"
    "eRange();g.selectNodeContents(e);return R(e)+'/'+(e.firstChild?R(g):'')+'/'+e.offsetLeft+','+e.offsetTop}).join(' ')+'"
    " '+d.scrollWidth+','+d.scrollHeight))});n=0;var d=document.querySelector('.c'),s=d.querySelector('span'),g='';['60px',"
    "'-9px','','100%'].forEach(function(v){s.style.top=v;g+=R(s)+' '+R(s.querySelector('i'))+' '+d.scrollWidth+','+d.scroll"
    "Height+';';s.style.left=v&&'290px';g+=R(s)+' '+d.scrollWidth+','+d.scrollHeight+' | '});fetch('/api/ish/w?v='+encodeUR"
    "IComponent(g));s.style.cssText='position:relative;left:12px;top:3px;background:#ff0';requestAnimationFrame(function(){"
    "setTimeout(function(){[2,3,4,5,6].forEach(function(i){var o='';for(var y=1;y<59;y+=3){for(var x=2;x<60;x+=4)o+={ff0000"
    ":'r',ffffff:'.'}[paintedFramePixel(x,60*i+y)]||'?';o+='/'}fetch('/api/ish/p'+i+'?v='+encodeURIComponent(o))})},0)});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
