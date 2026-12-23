/* css-contain-2 §4's `content-visibility: auto` over frames: which elements skip their contents as the page is scrolled, focused,
 * selected and changed, the sizes they remember (css-sizing-4 §5.1.1) and the events they are told by.
 * Chrome 159.0.8154.112's.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_DISPLAYLOCKAUTO_H
#define ENGINE_HOST_FIXTURE_DISPLAYLOCKAUTO_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DISPLAYLOCKAUTO[] =
    "<!doctype html><html><head><style>html{background:#fff}body{margin:0;font:16px/20px \"DejaVu Sans Mono\"}.a{content-vi"
    "sibility:auto}.b{width:100px;height:30px;background:#f00}.p{position:absolute}p{margin:0}</style></head><body><div id="
    "n1 class=a><div class=b></div></div><div id=n2 class=p style=\"left:120px;top:0;content-visibility:hidden;width:60px;h"
    "eight:60px;background:#00f\"><div class=b>TEXT</div></div><div id=n3 class=\"a p\" style=\"left:200px;top:0;background"
    ":#0f0\">block<div class=b></div></div><div id=f1 class=\"a p\" style=\"top:6000px;left:0;contain-intrinsic-size:auto 7"
    "px\"><div class=b id=c1></div><input id=fi></div><div id=f2 class=\"a p\" style=\"top:6000px;left:300px;contain-intrin"
    "sic-size:auto 11px\"><div class=b id=c2></div><div class=a id=f3><div class=b></div></div></div><div id=s1 class=p sty"
    "le=\"left:400px;top:0;width:100px;height:100px;overflow:auto\"><div style=\"height:9000px;position:relative\"><div cla"
    "ss=\"a p\" id=g1 style=\"top:1100px\"><p>x</div><div class=\"a p\" id=g2 style=\"top:1300px\"><p>x</div></div></div><s"
    "pan id=i1 class=a>span</span><div class=p style=\"top:0;left:700px;content-visibility:hidden\"><div id=h1 class=a><p>x"
    "</div></div>"
    "<script>"
    "var Q=[],q=function(k,v){Q.push(k+'?v='+encodeURIComponent(v))},$=function(i){return document.getElementById(i)},A=['n"
    "1','n3','f1','f2','g1','g2','i1'],V=function(e){return e.checkVisibility({contentVisibilityAuto:true})?1:0},W=function"
    "(e){return e.offsetWidth+'x'+e.offsetHeight+(e.firstElementChild?V(e.firstElementChild):'')},T=function(){return A.map"
    "(function(i){return i+' '+W($(i))}).join(' ')},L=[],N=function(n){return new Promise(function(r){var f=function(){n--?"
    "requestAnimationFrame(f):setTimeout(r,0)};f()})},G=function(){var m={};L.forEach(function(e){m[e.slice(0,-1)]=e});L=[]"
    ";return Object.keys(m).sort().map(function(k){return m[k]}).join(' ')},F=function(){var s=L.join(' ');L=[];return s};d"
    "ocument.addEventListener('contentvisibilityautostatechange',function(e){L.push(e.target.id+(e.skipped?'-':'+'))});new "
    "ResizeObserver(function(l){l.forEach(function(e){L.push('r:'+e.target.id+e.contentRect.width+','+e.contentRect.height)"
    "})}).observe($('c1'));q('a',T());(async function(){await N(3);q('b',T());q('be',G());scrollTo(0,5900);q('c0',T());awai"
    "t N(3);q('c',T());q('ce',F());scrollTo(0,0);await N(3);q('d',T());q('de',F());fi.focus({preventScroll:true});q('e0',T("
    "));await N(3);q('ee',F());fi.blur();getSelection().removeAllRanges();await N(3);q('e',T());q('ef',F());getSelection()."
    "selectAllChildren($('c2'));await N(3);q('g',T());q('ge',F());getSelection().removeAllRanges();await N(3);q('h',T());q("
    "'he',F());s1.scrollTop=300;await N(3);q('i',T());q('ie',F());s1.scrollTop=0;await N(3);F();var d=document.createElemen"
    "t('div');d.id='nw';d.className='a p';d.style.top='5000px';d.innerHTML='<div class=b></div>';document.body.append(d);q("
    "'j0',W(d));await N(3);q('j',W(d)+' '+F());d.style.top='10px';await N(3);q('k',W(d)+' '+F());d.remove();await N(2);docu"
    "ment.body.append(d);q('k1',W(d));await N(3);q('k2',W(d)+' '+F());d.style.contentVisibility='hidden';q('m0',W(d));await"
    " N(3);d.style.contentVisibility='auto';await N(3);q('m',W(d)+' '+F());d.remove();$('f1').style.containIntrinsicSize='9"
    "px';await N(2);q('o',W($('f1'))+' '+getComputedStyle($('f1')).containIntrinsicSize+' '+getComputedStyle($('n1')).conta"
    "inIntrinsicSize);c1.scrollIntoView();q('p0',scrollY);await N(3);q('p',T()+' '+$('f1').getBoundingClientRect().y);Q.for"
    "Each(function(u){fetch('/api/dlockauto/'+u)});})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
