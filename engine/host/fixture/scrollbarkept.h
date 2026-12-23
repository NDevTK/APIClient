/* The scroll bars a container has from its last layout (`scrollbarkept`), which css-overflow-3 §5.1 "Scrollbar Contributions
 * to Sizing" leaves open and Blink's PaintLayerScrollableArea keeps: content that passes the edge beside a bar and not
 * without, in the window (w), in a box (e), over both axes (x), beside a bar of `overflow-x: scroll` (s), and in a frame
 * whose first layout it is (f). A row is the client area and the scrolling area after each change; Chrome 159.0.8154.112's.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCROLLBARKEPT_H
#define ENGINE_HOST_FIXTURE_SCROLLBARKEPT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCROLLBARKEPT[] =
    "<!doctype html><html><head><style>body{margin:0;font:10px/10px \"DejaVu Sans Mono\"}.f{float:left;width:50%;height:10p"
    "x;min-width:640px}.e{position:absolute;left:0;top:0;width:100px;height:50px;overflow:auto}.e i{display:block;height:40"
    "px}.e b{float:left;width:50px;height:10px}iframe{position:absolute;top:100px;width:100px;height:50px;border:0}</style>"
    "</head><body>"
    "<script>"
    "var R=document.documentElement,D=document.body,o=[],A=function(h){D.insertAdjacentHTML('beforeend',h)},W=function(n){o"
    ".push(n+':'+[R.clientWidth,R.clientHeight,R.scrollHeight])},S=function(k){fetch('/api/kept/'+k+'?v='+encodeURIComponen"
    "t(o.join('|')));o=[]};W('empty');A('<div style=\"height:'+(innerHeight-10)+'px\"></div><div class=f></div><div class=f"
    "></div>');W('band');A('<p id=t style=\"clear:both;height:900px\">');W('tall');t.remove();W('band after tall');D.lastCh"
    "ild.remove();W('one');A('<div class=f></div>');W('band after one');S('w');A('<div id=e class=e><i></i><b></b><b></b></"
    "div>');var E=function(n){o.push(n+':'+[e.clientWidth,e.clientHeight,e.scrollWidth,e.scrollHeight])},P=function(h){e.in"
    "sertAdjacentHTML('beforeend',h)};E('band');P('<p id=u style=\"clear:both;height:90px\">');E('tall');u.remove();E('band"
    " after tall');e.style.height='49px';E('over');e.style.height='50px';E('band after over');e.style.height='61px';E('fits"
    " beside');e.style.height='50px';E('band again');S('e');e.innerHTML='<p id=v style=\"width:100px;height:50px;margin:0\""
    "></p>';E('exact');v.style.height='60px';E('high');v.style.height='50px';E('exact after high');v.style.width='110px';E("
    "'wide');v.style.width='100px';E('exact after wide');v.style.cssText+=';width:110px;height:60px';E('both');v.style.cssT"
    "ext+=';width:100px;height:50px';E('exact after both');v.style.cssText+=';width:90px;height:50px';E('narrow after both'"
    ");v.style.cssText+=';width:90px;height:60px';E('high after both');v.style.cssText+=';width:85px;height:50px';E('beside"
    "');S('x');e.style.overflowX='scroll';v.style.cssText='width:80px;height:40px;margin:0';E('scroll');v.style.height='35p"
    "x';E('scroll fits');v.style.height='36px';E('scroll over');v.style.height='35px';E('scroll fits after');S('s');['<i></"
    "i><b></b><b></b>','<i></i><b></b>','<i></i><i></i>'].forEach(function(h,i){var f=document.createElement('iframe');f.st"
    "yle.left=i*110+'px';f.onload=function(){requestAnimationFrame(function(){requestAnimationFrame(function(){var r=f.cont"
    "entDocument.documentElement;o=[[r.clientWidth,r.clientHeight,r.scrollHeight]+''];S('f'+i)})})};f.srcdoc='<!doctype htm"
    "l><style>body{margin:0}i{display:block;height:40px}b{float:left;width:50px;height:10px}</style>'+h;D.appendChild(f)});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
