/* Every longhand set through var() to a value its grammar refuses, laid out and painted: each element beside one with the
   property `unset`, in pairs of 12px boxes, whose sizes and pixels in the page's own last frame must be the same. A row for
   each bad value; the properties this engine applies nowhere yet are left out. Chrome 159.0.8154.112 finds them so.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_VARPAINT_H
#define ENGINE_HOST_FIXTURE_VARPAINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_VARPAINT[] =
    "<!doctype html><html><head><style>body{margin:0;font:8px/1 serif}.c{position:absolute;width:12px;height:12px;overflow:"
    "hidden;background:#eee}.c div{background:#9cf;border:1px solid #369;color:#c00}</style></head><body>"
    "<script>"
    "var V=['foo','-1px','calc(1px + 1s)','1px 2px 3px 4px 5px',' '],s=getComputedStyle(document.body),P=[].slice.call(s).f"
    "ilter(function(p){return p.slice(0,2)!='--'&&!/^(column-(fill|span|wrap)|dominant-b|font-(language|size-a|variant-(alt"
    "|em))|scrollbar|text-(comb|orie)|transition-b|unicode)/.test(p)}),E=[],h='',n=0;V.forEach(function(v,i){P.forEach(func"
    "tion(p){if(CSS.supports(p,v)||n>5200)return;for(var k=0;k<2;k++,n++)h+='<div class=c style=\"left:'+(n%96)*13+'px;top:"
    "'+(n/96|0)*13+'px;--v:'+v+'\"><div style=\"'+p+':'+(k?'unset':'var(--v)')+'\">ab<b>c</b></div></div>';E.push([i,p])})}"
    ");document.body.innerHTML=h;var C=document.body.children;requestAnimationFrame(function(){setTimeout(function(){V.forE"
    "ach(function(v,i){var o=[];E.forEach(function(e,j){if(e[0]!=i)return;var a=C[2*j].firstChild,b=C[2*j+1].firstChild,x=("
    "2*j%96)*13,y=(2*j/96|0)*13;if(a.offsetWidth!=b.offsetWidth||a.offsetHeight!=b.offsetHeight)o.push(e[1]+' '+a.offsetWid"
    "th+','+a.offsetHeight+'|'+b.offsetWidth+','+b.offsetHeight);for(var t=1;t<12;t+=5)if(paintedFramePixel(x+t,y+t)!=paint"
    "edFramePixel(x+13+t,y+t))o.push(e[1]+' '+t)});fetch('/api/vpt/'+i+'?v='+encodeURIComponent(o.join(' ')||E.length>300&&"
    "'same'))})},0)});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
