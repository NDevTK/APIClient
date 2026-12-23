/* css-contain-2 §4's content-visibility and css-sizing-4 §5.1's contain-intrinsic-*: the sizes of an element that skips its contents and
 * of what is in them, the values, and what innerText, focus, elementsFromPoint, scrollIntoView, checkVisibility and counters make of
 * them. Chrome 159.0.8154.112's.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_DISPLAYLOCK_H
#define ENGINE_HOST_FIXTURE_DISPLAYLOCK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DISPLAYLOCK[] =
    "<!doctype html><html><head><style>body{margin:0;font:16px/20px \"DejaVu Sans Mono\"}.h{content-visibility:hidden}.b{wi"
    "dth:100px;height:30px;background:red}p{margin:0}</style></head><body><div id=D></div>"
    "<script>"
    "var q=function(k,v){fetch('/api/dlock/'+k+'?v='+encodeURIComponent(v))},R=function(e){var r=e.getBoundingClientRect(),"
    "d=D.getBoundingClientRect();return [r.x-d.x,r.y-d.y,r.width,r.height].map(function(v){return +v.toFixed(1)}).join()},$"
    "=function(i){return document.getElementById(i)},S=function(s){return CSS.supports(s)},I=\"<img id=t class=h src=\\\"da"
    "ta:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' width='40' height='50'/>\\\"\";[['<div id=t class=h>text<div "
    "class=b id=c></div></div>'],['<div id=t class=h style=\"contain-intrinsic-size:50px 60px;display:inline-block\">text<d"
    "iv class=b id=c></div></div>'],['<div id=t class=h style=\"contain-intrinsic-size:auto 50px none;display:inline-block"
    "\">text</div>'],['<div id=t class=h style=\"contain-intrinsic-block-size:44px;contain-intrinsic-inline-size:auto 33px;"
    "float:left;padding:3px\">text</div>'],['<div id=t class=h style=\"contain-intrinsic-height:70px;display:grid;grid-temp"
    "late-columns:repeat(2,20px);gap:5px\"><p>a<p>b<p>c</div>'],['<div id=t class=h style=\"contain-intrinsic-height:70px;d"
    "isplay:flex\"><p>a<p>b<p>c</div>'],['<div id=t class=h style=\"display:grid;grid-template:10px 20px/30px\"><p id=c>b</"
    "div>'],['<span id=t class=h>inline <b id=c>text</b></span>'],['<table id=t class=h><tr><td id=c>cell</table>'],['<tabl"
    "e><tr><td id=t class=h style=\"contain-intrinsic-size:20px\"><p id=c>cell</table>'],['<div id=t class=h style=\"height"
    ":40px;overflow:auto;width:100px\"><div style=\"height:400px\" id=c></div></div>'],['<div id=t class=h style=\"contain:"
    "size;contain-intrinsic-size:5px 25px\">z</div>'],['<div id=t style=\"contain:size;contain-intrinsic-size:auto 5px auto"
    " none\">z</div>'],['<div id=t style=\"contain:size;contain-intrinsic-size:auto 5px 1em;width:min-content\">z</div>'],["
    "'<div id=t style=\"contain-intrinsic-size:5px 25px\">z</div>'],['<div id=t hidden=until-found>found<div class=b id=c><"
    "/div></div>'],['<div id=t hidden=UNTIL-found style=\"display:inline\">found<i id=c>2</i></div>'],['<div style=\"displa"
    "y:flex;width:200px\"><div id=t class=h style=\"contain-intrinsic-width:30px;flex:0 1 auto\"><p id=c>text</div></div>']"
    ",['<div id=t class=h style=\"position:absolute;contain-intrinsic-size:31px 17px;border:1px solid\"><p id=c>text</div>'"
    "],['<div id=t class=h style=\"margin:10px 0\"><p id=c style=\"margin:20px 0\">text</div><p>after']].forEach(function(a"
    ",i){D.innerHTML=a[0]+'<p id=n>next</p>';var t=$('t'),c=$('c'),s=getComputedStyle(t);q('t'+i,[[t.offsetWidth,t.offsetHe"
    "ight,t.clientHeight,s.display=='inline'?0:t.scrollHeight],R(t),R($('n')),s.contentVisibility,s.display,s.contain,s.con"
    "tainIntrinsicSize,t.checkVisibility(),c&&c.checkVisibility(),c&&R(c)].join(' '))});D.innerHTML=I+'>';q('i0',$('t').off"
    "setWidth+' '+$('t').offsetHeight);D.innerHTML=I+' style=\"contain-intrinsic-size:12px 13px\">';q('i1',$('t').offsetWid"
    "th+' '+$('t').offsetHeight);D.innerHTML=I+' style=\"contain-intrinsic-size:12px 13px;width:30px\">';q('i2',$('t').offs"
    "etWidth+' '+$('t').offsetHeight);q('s0',[S('content-visibility:auto'),S('content-visibility:none'),S('contain-intrinsi"
    "c-size:auto none'),S('contain-intrinsic-size:1px 2px 3px'),S('contain-intrinsic-size:-1px'),S('contain-intrinsic-size:"
    "10%'),S('contain-intrinsic-width:auto'),S('contain-intrinsic-width:none auto'),S('contain-intrinsic-width:calc(1px - 2"
    "px)'),S('contain-intrinsic-height:1px 2px')].join());D.innerHTML='<div id=t></div>';var t=$('t');['1px','1px 1px','aut"
    "o 1px 2px','auto 1px auto 1px','none','auto none','none 3em','calc(1px + 1em) auto 2em','inherit','auto auto 1px','AUT"
    "O 1PX NONE'].forEach(function(v,i){t.style.cssText='';t.style.containIntrinsicSize=v;var c=getComputedStyle(t);q('v'+i"
    ",[t.style.cssText,c.containIntrinsicSize,c.containIntrinsicWidth,c.containIntrinsicHeight,c.containIntrinsicInlineSize"
    ",c.containIntrinsicBlockSize].join('|'))});t.style.cssText='contain-intrinsic-inline-size:3px;contain-intrinsic-block-"
    "size:auto 4px';q('l0',t.style.cssText+'|'+getComputedStyle(t).containIntrinsicSize);D.innerHTML='<div id=o>outer <b cl"
    "ass=h style=\"display:block\" id=b>skipped <i id=i>inner</i></b> after</div>';q('x0',JSON.stringify([$('o').innerText,"
    "$('b').innerText,$('i').innerText,$('i').textContent]));D.innerHTML='<div id=f class=h tabindex=0 style=\"contain-intr"
    "insic-size:50px\"><button id=a>x</button><a href=# id=e tabindex=0>y</a></div>';var A=function(i){$(i).focus();return "
    "document.activeElement.id||document.activeElement.tagName};q('f0',[A('a'),A('e'),A('f')].join());var r=$('f').getBound"
    "ingClientRect(),H=document.elementsFromPoint(r.x+5,r.y+5).map(function(e){return e.id||e.tagName}).join();q('e0',H);D."
    "innerHTML='<div id=t class=h style=\"height:40px;overflow:auto;width:100px\"><div style=\"height:400px\"></div><p id=c"
    ">x</div>';var z=$('t').scrollHeight;$('c').scrollIntoView();q('z0',[z,$('t').scrollTop].join());D.innerHTML='<div id=t"
    " style=\"opacity:0\"><p id=c style=\"visibility:hidden\">x</p><p id=e style=\"display:contents\">y</p></div>';q('c0',["
    "$('c').checkVisibility(),$('c').checkVisibility({checkOpacity:true}),$('c').checkVisibility({opacityProperty:true}),$("
    "'c').checkVisibility({checkVisibilityCSS:true}),$('c').checkVisibility({visibilityProperty:true}),$('t').checkVisibili"
    "ty({visibilityProperty:true}),$('e').checkVisibility(),document.createElement('p').checkVisibility(),Element.prototype"
    ".checkVisibility.length].join());D.innerHTML='<ol class=h><li>a<li>b</ol><ol><li id=c>c</ol><div style=\"counter-reset"
    ":k 5\"><div class=h style=\"counter-increment:k\"><p style=\"counter-increment:k 7\"></div><p id=e></div>';q('n0',R($("
    "'c'))+' '+R($('e')));var E=new ContentVisibilityAutoStateChangeEvent('x',{skipped:true,bubbles:true});q('y0',[E.skippe"
    "d,E.bubbles,E.cancelable,E instanceof Event,new ContentVisibilityAutoStateChangeEvent('x').skipped].join());D.innerHTM"
    "L='';"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
