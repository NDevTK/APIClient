/* The marker boxes document (css-lists-3 §3 Markers), each case a list whose measures or pixels a statement reads:
   - `inside`: how far a list item's text starts from its content edge after an inside marker, by its style.
   - `ordinal`: the number each item of a list shows, read as the width of a marker that repeats one letter that often.
   - `height`: the height of a list item by what it holds, and where the text after its marker is.
   - `outside`: the box the ink of an outside marker fills, from its item's content edge.
   Each value is Chrome 159.0.8154.112's for this page's own bytes.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LISTMARKER_H
#define ENGINE_HOST_FIXTURE_LISTMARKER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LISTMARKER[] =
    "<!doctype html><html><meta charset=utf-8><style>"
    "@counter-style n{system:additive;additive-symbols:1 'x';suffix:''}"
    "@counter-style own{system:cyclic;symbols:'\\2192' '+';prefix:'(';suffix:') '}"
    "body{margin:0;font:16px/20px Arial;width:400px}ul,ol,p,dl{margin:0}#o *{list-style:n inside}#o ol,#o ul{padding:0}"
    ".m1::marker{content:'ab'}.m2::marker{content:counter(list-item) '/ ';color:#f00}.m3::marker{font-size:32px}"
    ".m4::marker{content:none}#s ul{display:flow-root;height:44px;padding:0 40px}.r{direction:rtl}"
    "</style><body><div id=w></div><div id=o></div><div id=h></div>"
    "<div id=s style='position:absolute;left:0;top:0;width:280px;background:#fff'></div><script>"
    "function E(h,i){var d=document.getElementById(i);d.innerHTML=h;return d}"
    "function X(li){var t=document.createTreeWalker(li,4),n=t.nextNode(),r=document.createRange();r.setStart(n,0);"
    "r.setEnd(n,1);var a=r.getBoundingClientRect(),b=li.getBoundingClientRect();"
    "return Math.round((getComputedStyle(li).direction==='rtl'?b.right-a.right:a.left-b.left)*100)/100}"
    "var out=['disc','circle','square','disclosure-open','disclosure-closed','decimal','lower-roman','upper-alpha','lower-greek',"
    "'\"- \"','own','none','cjk-ideographic','decimal-leading-zero','symbols(\"*\")'].map(function(t){"
    "return X(E('<ul style=\\'padding:0;list-style:inside '+t+'\\'><li>x','w').querySelector('li'))});"
    "out=out.concat(['<ol style=\"padding:0;list-style-position:inside;font-size:24px\"><li>x','<ul style=\"padding:0;list-style-position:inside;"
    "font-size:24px\"><li>x','<ul dir=rtl style=\"padding:0;list-style-position:inside\"><li>x','<ol dir=rtl style=\"padding:0;"
    "list-style-position:inside\"><li value=12>x','<ul style=\"padding:0;list-style:inside\"><li class=m1>x','<ol style=\"padding:0;"
    "list-style:inside decimal\"><li class=m2 value=7>x','<ul style=\"padding:0;list-style:inside\"><li class=m3>x','<ul style=\"padding:0;"
    "list-style:inside\"><li class=m4>x'].map(function(h){return X(E(h,'w').querySelector('li'))}));"
    "fetch('/api/lm/inside?v='+out.join('_'));E('','w');"
    "out=['<ol><li>a<li>a<li>a','<ol start=5><li>a<li>a','<ol start=-1><li>a<li>a<li>a<li>a','<ol reversed><li>a<li>a<li>a',"
    "'<ol reversed start=2><li>a<li>a<li>a','<ol><li>a<li value=6>a<li>a','<ol><li>a<ol><li>a<li>a</ol><li>a',"
    "'<ol><li>a<ul><li>a<li>a</ul><li>a','<ol><li>a<li style=display:none>a<li>a','<ol><li>a<li style=display:block>a<li>a',"
    "'<div><div style=display:list-item>a</div><div style=display:list-item>a</div></div>','<li>a</li><p><li>a',"
    "'<ol><div><li>a</div><div><li>a</div><li>a','<ol style=\"counter-reset:list-item 4\"><li>a<li>a','<ol><li>a<li "
    "style=\"counter-increment:list-item 3\">a<li>a','<ol><li>a<li style=\"counter-set:list-item 9\">a<li>a','<ol reversed><li>a<li "
    "style=display:none>a<li>a','<ol><li value=x>a<li value=\" 3\">a','<menu><li>a<li>a</menu><dir><li>a','<ol start=3><li>a<ol "
    "start=7><li>a</ol><li>a','<ul><li value=4>a<li>a','<ol reversed><li>a<li value=8>a<li>a','<ol><li>a<dl><li>a</dl><li>a']"
    ".map(function(h){E(h,'o');var r=[];document.querySelectorAll('#o *').forEach(function(e){var c=getComputedStyle(e);"
    "if(c.display==='list-item'){var w=X(e);r.push(Math.round(w/8*100)/100)}});return r.join('.')});"
    "fetch('/api/lm/ordinal?v='+out.join('_'));E('','o');"
    "out=['<li>','<li><p></p>','<li>x','<li><p>x','<li><p style=\"margin:7px 0\">x','<li class=m4>','<li "
    "style=\"list-style:none\">','<li style=\"line-height:40px\">','<li><div style=\"line-height:40px\">x','<li><img width=30 "
    "height=30>','<li style=\"list-style-position:inside\"><p>x','<li style=\"list-style-position:inside\"><p style=\"margin:7px 0\">x',"
    "'<li style=\"list-style-position:inside\">','<li><div style=\"float:left\">x</div>','<li><ul><li>x','<li><ul><li>','<li><div "
    "style=\"overflow:hidden\">x','<li style=\"overflow:hidden\">','<li style=\"height:5px\">','<li><table style=\"border-spacing:2px\"><tr><td>x','<li><div "
    "style=\"display:flex\">x','<li><br>x','<li style=\"padding:3px\">'].map(function(h){var li=E('<ul>'+h,'h').querySelector('li'),"
    "t=document.createTreeWalker(li,4).nextNode(),y='';if(t){var r=document.createRange();r.selectNodeContents(t);"
    "y=r.getBoundingClientRect().top-li.getBoundingClientRect().top}return Math.round(li.offsetHeight*100)/100+'.'+y});"
    "fetch('/api/lm/height?v='+out.join('_'));E('','h');"
    "E(['<li>','<li style=list-style-type:circle>','<li style=list-style-type:square>','<li style=list-style-type:disclosure-open>',"
    "'<li style=list-style-type:disclosure-closed>','<li style=list-style-type:decimal value=17>','<li style=list-style-type:upper-roman "
    "value=4>','<li style=font-size:24px;line-height:40px>','<li class=m1>','<li class=r>','<li class=r style=list-style-type:decimal "
    "value=3>','<li><p style=margin:5px>','<li style=padding-top:9px><p></p>','<li style=\"padding-left:20px\">',"
    "'<li style=\"color:#f00\">','<li style=\"border-left:4px solid #fff\">'].map(function(h){return '<ul>'+h+'</ul>'}).join(''),'s');"
    "requestAnimationFrame(function(){setTimeout(function(){for(var o=[],i=0;i<16;i++){"
    "for(var e=[99,99,-99,-99],y=0;y<44;y++)for(var x=0;x<40;x++){var r=i===9||i===10,"
    "v=parseInt(paintedFramePixel(r?240+x:x,i*44+y).slice(2,4),16),d=r?x:x-40;"
    "if(v<160){e[0]=Math.min(e[0],d);e[1]=Math.min(e[1],y);e[2]=Math.max(e[2],d);e[3]=Math.max(e[3],y)}}o.push(e.join('.'))}"
    "fetch('/api/lm/outside?v='+o.join('_'))},0)});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
