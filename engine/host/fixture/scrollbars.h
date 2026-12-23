/* Classic scroll bars in Chrome 159.0.8154.112 on desktop Linux: css-overflow-3 §5.1 "Scrollbar Contributions to Sizing",
 * the boxes, the client areas, the scrolling areas and the resolved sizes of scroll containers of every kind of box, in one
 * another and beside their siblings (r, the boxes of what they hold after each); the window's bars (w); and what a point on
 * a bar is on (h). One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
 * test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCROLLBARS_H
#define ENGINE_HOST_FIXTURE_SCROLLBARS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCROLLBARS[] =
    "<!doctype html><html><head><style>body{margin:0;font:10px/10px \"DejaVu Sans Mono\"}.s{width:100px;height:80px;overflo"
    "w:auto;position:relative}.h{height:200px}.w{width:150px;height:10px}.r{position:absolute;right:0;bottom:0;width:7px;he"
    "ight:9px}</style></head><body>"
    "<script>"
    "var h='<p class=h style=\"margin:0\"></p>',w='<p class=w style=\"margin:0\"></p>',r='<b class=r></b>',s=function(c,t){"
    "return '<div class=s style=\"'+(t||'')+'\">'+c+'</div>'},T=[s(h),s(w),s(h+w),s('x'),s('x','overflow:scroll'),s('<p sty"
    "le=\"margin:0;width:90px;height:100px\"></p>'),s('<p style=\"margin:0;width:90px;height:75px\"></p>'),s('<p style=\"ma"
    "rgin:0;width:100px;height:80px\"></p>'),s(h+r),s(h+w+r,'padding:5px;border:3px solid'),s(h+w+r,'padding:5px;border:3px"
    " solid;box-sizing:border-box'),s(h+w+r,'direction:rtl'),s(h,'direction:rtl;padding:4px 9px'),s(w,'height:auto'),s('x',"
    "'height:auto;overflow-x:scroll'),s(h,'height:auto;max-height:50px'),s(h,'width:auto'),s('<p style=\"margin:0;width:50%"
    ";height:50%\"></p>'+h),s(h,'overflow:hidden auto'),s(h+w,'overflow:hidden scroll'),s(h+w,'overflow-x:clip;overflow-y:v"
    "isible'),s('<p style=\"width:100px;height:200px;margin:0\"></p>','display:inline-block;width:auto;height:auto;max-heig"
    "ht:50px'),s('<p style=\"width:60px;height:200px;margin:0\"></p>','float:left;width:auto;height:50px'),s('<p style=\"wi"
    "dth:60px;height:200px;margin:0\"></p>','position:absolute;width:auto;height:50px'),s('<p style=\"width:60px;height:200"
    "px;margin:0\"></p>','width:max-content'),s('<p style=\"width:60px;height:20px;margin:0\"></p>','width:max-content;over"
    "flow:scroll;height:auto'),s('<p style=\"width:60px;height:200px;margin:0\"></p>','width:min-content;overflow-y:scroll'"
    "),'<div style=\"display:flex;width:200px\">'+s(h,'flex:1;height:60px')+s('a')+'</div>','<div style=\"display:flex;widt"
    "h:200px;height:70px\">'+s(h,'height:auto;flex:1')+s(h,'height:auto;width:auto')+'</div>','<div style=\"display:flex;fl"
    "ex-direction:column;width:120px;height:90px\">'+s(h,'height:auto;flex:1;min-height:0;width:auto')+'<p style=\"margin:0"
    ";height:20px\"></p></div>','<div style=\"display:grid;grid:60px/1fr 1fr;width:200px\">'+s(h,'height:auto;width:auto')+"
    "s('b','height:auto;width:auto')+'</div>','<div style=\"display:grid;grid:auto/auto auto;width:200px\">'+s(h,'width:aut"
    "o')+s('b','height:auto;width:auto')+'</div>',s(h,'display:flex'),s('<p style=\"flex:none;width:50px;height:200px;margi"
    "n:0\"></p><p style=\"flex:1;margin:0\"></p>','display:flex'),s('<p style=\"margin:0;height:50px\"></p><p style=\"margi"
    "n:0;height:50px\"></p>','display:grid;grid:auto/1fr 1fr'),s('<p style=\"margin:0;height:90px\"></p><p style=\"margin:0"
    "\"></p>','display:grid;grid:auto/1fr 1fr'),s(s(h,'height:60px;width:auto')+h),s(s(h,'height:70px;width:auto')),s(s(w,'"
    "height:auto;width:auto')+'<p style=\"margin:0;height:62px\"></p>'),s('aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjj"
    "j kkkk llll mmmm nnnn oooo','height:49px'),s('aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj','height:50px;white-sp"
    "ace:nowrap'),s(h,'width:10px'),s(h+w,'width:20px;height:12px'),s(h+w,'width:20px;height:12px;box-sizing:border-box;pad"
    "ding:2px'),s('<p style=\"position:absolute;top:100px;width:5px;height:5px;margin:0\"></p>'),s('<p style=\"position:abs"
    "olute;top:-100px;left:-9px;width:5px;height:5px;margin:0\"></p>'),s('<p style=\"margin:0;height:75px;transform:scale(1"
    ".2);transform-origin:0 0\"></p>'),'<table style=\"border-spacing:0\"><tr><td>'+s(h,'width:auto')+'<td>abc</table>','<t"
    "extarea style=\"width:80px;height:30px;padding:0;border:0\" class=s>a\\nb\\nc\\nd\\ne</textarea>','<fieldset class=s s"
    "tyle=\"padding:0;border:0;margin:0;min-width:0\">'+h+'</fieldset>','<button class=s style=\"padding:0;border:0\">'+h+'"
    "</button>','<select class=s multiple style=\"padding:0;border:0\"><option>a<option>b<option>c<option>d<option>e<option"
    ">f<option>g</select>',s(h,'scrollbar-width:thin'),s(h+w,'scrollbar-width:none'),s('x','scrollbar-gutter:stable'),s('x'"
    ",'scrollbar-gutter:stable both-edges'),s(h,'columns:2;column-gap:0;height:80px'),s('<p style=\"margin:0;float:right;wi"
    "dth:20px;height:90px\"></p><p style=\"margin:0\">text</p>'),s('<p style=\"margin:0;width:100%;padding:0 5px;height:10p"
    "x\"></p>'),s(h,'min-height:90px;max-height:120px;height:auto'),s(h,'resize:both'),'<div style=\"display:grid;grid:auto"
    "/1fr 1fr;width:200px\">'+s(h,'height:auto;width:auto')+s(h+w,'height:auto;width:auto;max-height:50px')+s('b','height:a"
    "uto;width:auto')+'</div>','<div style=\"display:grid;grid:auto 1fr/1fr;width:200px;height:120px\">'+s('b','height:auto"
    ";width:auto')+s('<div style=\"height:50%\"></div>'+h,'height:auto;width:auto;min-height:0')+'</div>'];var D=document.c"
    "reateElement('div');D.style.cssText='width:300px;height:300px;position:relative';document.body.appendChild(D);var Q=fu"
    "nction(e){var c=getComputedStyle(e),b=e.getBoundingClientRect(),d=D.getBoundingClientRect();return [e.offsetWidth,e.of"
    "fsetHeight,e.clientWidth,e.clientHeight,e.clientLeft,e.scrollWidth,e.scrollHeight,c.width,c.height]+''},P=function(e){"
    "var b=e.getBoundingClientRect(),d=D.getBoundingClientRect();return [b.left-d.left,b.top-d.top,b.width,b.height].map(fu"
    "nction(v){return +v.toFixed(1)})+''};T.forEach(function(t,i){if([41,49,54,55,56].indexOf(i)>=0)return;D.innerHTML=t;fe"
    "tch('/api/scb/r'+i+'?v='+encodeURIComponent([].map.call(D.querySelectorAll('.s'),function(e){return Q(e)+' '+[].map.ca"
    "ll(e.children,P).join(' ')}).join('|')))});D.innerHTML='<p id=f style=\"position:fixed;right:0;bottom:0;width:9px;heig"
    "ht:9px;margin:0\"></p><p id=a style=\"position:absolute;margin:0;width:50vw;height:10vh\"></p><p id=c style=\"margin:0"
    ";height:5px\"></p>';D.style.cssText='position:static';var W=function(){var d=document.documentElement;return [innerWid"
    "th,innerHeight,d.clientWidth,d.clientHeight,d.offsetWidth,d.scrollWidth,d.scrollHeight,document.body.clientWidth,visua"
    "lViewport.width,visualViewport.height]+' '+P(f)+' '+P(a)+' '+P(c)},o=W();D.style.height='3000px';o+='|'+W();D.style.wi"
    "dth='2000px';o+='|'+W();D.style.height='';o+='|'+W();D.style.width='';document.documentElement.style.overflowY='scroll"
    "';o+='|'+W();document.documentElement.style.overflow='hidden';D.style.height='3000px';o+='|'+W();document.documentElem"
    "ent.style.overflow='';document.body.style.overflow='scroll';o+='|'+W();document.body.style.overflow='';document.dir='r"
    "tl';o+='|'+W();document.dir='';document.documentElement.style.scrollbarWidth='none';o+='|'+W();fetch('/api/scb/w?v='+e"
    "ncodeURIComponent(o));document.documentElement.style.scrollbarWidth='';D.style.cssText='width:100px;height:80px;overfl"
    "ow:scroll;position:absolute;left:0;top:0';D.innerHTML='<p style=\"width:10px;height:300px;margin:0\"></p>';document.bo"
    "dy.style.height='3000px';o='';[[95,20],[50,75],[95,75],[1270,300],[1264,300]].forEach(function(q){var e=document.eleme"
    "ntFromPoint(q[0],q[1]);o+=(e?e.nodeName:'null')+'/'+document.elementsFromPoint(q[0],q[1]).length+' '});fetch('/api/scb"
    "/h?v='+encodeURIComponent(o))"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
