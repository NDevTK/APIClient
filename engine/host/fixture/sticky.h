/* css-position-3 §3.4 "Sticky positioning" in Chrome 159.0.8154.112: the client rectangle, offsetLeft and offsetTop of sticky boxes at
 * seven scroll positions of a container, the four insets, percentages, margins, padding, tables, flex and grid items, inline
 * boxes, boxes in one another and in scroll containers in one another among them (r); in a window (w); and what a point, a Range,
 * scrollIntoView (h) and an IntersectionObserver (i) read of them, and the painted ones (p).
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_STICKY_H
#define ENGINE_HOST_FIXTURE_STICKY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_STICKY[] =
    "<!doctype html><html><head><style>body{margin:0;font:10px/10px \"DejaVu Sans Mono\"}.c{position:absolute;left:0}.s{wid"
    "th:100px;height:100px;overflow:hidden;position:relative}.y{position:sticky;background:#f00}.b{width:40px;height:20px;b"
    "ackground:#f00}.h{height:300px}.w{width:300px}table{border-spacing:0}td,th{padding:0;width:40px;height:20px}</style></"
    "head><body>"
    "<script>"
    "var y=function(s,h,c){return '<div class=\"b y '+(c||'')+'\" style=\"'+s+'\">'+(h||'')+'</div>'},F='<div style=\"heigh"
    "t:40px\"></div>',L='<div style=\"height:300px\"></div>',A='<i style=\"position:absolute;top:500px;width:1px;height:1px"
    "\"></i>',s=function(h,t){return '<div class=s style=\"'+(t||'')+'\">'+h+'</div>'},T=[s(F+y('top:10px')+L),s(F+y('top:0"
    "')+L+A,'padding:15px;box-sizing:border-box'),s(F+'<div style=\"height:100px;padding:5px;margin:7px;border:3px solid\">"
    "'+F+y('top:10px;margin:6px 4px')+'</div>'+L),s(L+y('bottom:10px')+L),s(L+y('bottom:0;margin:8px')+F+A,'padding:12px'),"
    "s(F+y('top:20px;bottom:30px;height:60px')+L+y('top:0;bottom:0')+L),s('<div class=w>'+F+y('left:10px;margin-left:60px')"
    "+y('right:10px;margin-left:200px')+y('left:5px;top:5px')+L+'</div>'),s(F+y('top:25%')+y('top:calc(10% + 3px);margin:3p"
    "x')+L+A,'padding:10px'),s(F+'<div class=y style=\"top:10px;height:90px;width:50px;background:#0f0\">'+F+y('top:15px')+"
    "'</div>'+L),s(F+'<div class=y style=\"top:10px;height:90px;width:50px\">'+s(F+y('top:3px')+L,'width:40px;height:30px')"
    "+y('bottom:0')+'</div>'+L),s(F+'<div style=\"position:relative;top:30px;height:120px\">'+y('top:10px','<i style=\"posi"
    "tion:absolute;left:3px;top:4px;width:5px;height:5px\"></i><i style=\"display:block;height:7px\"></i>')+'</div>'+L),s(F"
    "+'<div style=\"line-height:20px\">ab<span class=\"y\" style=\"top:10px\">cd<i style=\"display:inline-block;width:5px;h"
    "eight:5px\"></i></span>ef</div>'+L),s(F+'<div style=\"display:flex;height:150px\">'+y('top:0;align-self:flex-start')+y"
    "('top:0;height:auto')+'</div>'+L),s(F+'<div style=\"display:grid;grid:50px 90px/40px 40px\">'+y('top:0')+y('top:0;alig"
    "n-self:end')+y('bottom:0')+y('top:5px;grid-row:1/3;grid-column:2')+'</div>'+L),s(F+'<table><thead><tr><th class=y styl"
    "e=\"top:0\">a<th>b<tbody><tr><td class=y style=\"left:0\">c<td>d<tr><td>e<td class=y style=\"top:20px\">f</table>'+L),"
    "s(F+'<table><thead class=y style=\"top:5px\"><tr><th>a<th>b<tbody><tr><td>c<td>d<tr class=y style=\"top:25px\"><td>e<t"
    "d>f<tr><td>g<tr><td>g<tfoot class=y style=\"bottom:5px\"><tr><td>h</table>'+L),s(F+'<table style=\"border-spacing:4px;"
    "border:2px solid\"><caption>x</caption><tr><th class=y style=\"top:3px\">a<tr><td>c</table>'+L),s(F+y('top:auto')+y('t"
    "op:-10px')+y('top:10px;transform:translate(3px,5px)')+L),s(F+'<div style=\"transform:translate(5px,5px) scale(2);trans"
    "form-origin:0 0;height:200px;width:50px\">'+y('top:10px')+'</div>'+L),s(F+y('top:10px;height:150px')+L+y('bottom:5px;h"
    "eight:130px')+L),s('<div class=w dir=rtl>'+F+y('left:0;right:0;width:150px')+L+'</div>'),s(F+'<div style=\"float:left;"
    "height:80px\">'+y('top:4px')+'</div><div class=\"b y\" style=\"float:right;top:6px\"></div>'+L),s('<div style=\"height"
    ":60px;overflow:visible\">'+y('top:0;margin-bottom:-50px')+'<div style=\"height:200px\"></div>'+y('top:5px')+'</div>'+L"
    "),s(F+'<div style=\"overflow-x:hidden;overflow-y:clip;height:200px\">'+y('top:10px')+'<div class=w>'+y('left:4px;margi"
    "n-left:80px;top:15px')+'</div></div>'+L),s(F+'<ul style=\"margin:0;padding:0 0 0 20px\"><li class=y style=\"top:3px\">"
    "li</ul>'+L),s(y('top:10px;margin-top:-5px')+L+y('top:0;display:inline-block')+L),s(F+y('top:10.4px;height:20.3px')+L+y"
    "('bottom:12.7%;margin:0 3.3px;height:19.7px')+L),s(L+'<table style=\"border-spacing:4px;border:2px solid\"><caption>x<"
    "/caption><tr><td>a<tr><th class=y style=\"bottom:0\">c</table>'+L),s(F+'<table class=y style=\"top:5px\"><caption>x</c"
    "aption><tr><td>a</table>'+L+'<table><caption class=y style=\"top:2px\">y</caption><tr><td>a<tr><td>b</table>'+L),s(F+'"
    "<div style=\"line-height:20px;height:60px\">ab<span class=\"y\" style=\"top:10px;margin:15px 0;padding:2px\">cd</span>"
    " <span class=y style=\"bottom:0\">x</span></div>'+L),s('<div style=\"display:contents\" class=y><div class=b>'+F+'</di"
    "v></div>'+F+'<div style=\"position:absolute;top:500px;height:10px;width:10px\"></div>'+y('top:3px'),'padding:5px'),s(L"
    "+'<div style=\"height:200px\">'+y('bottom:0')+y('position:absolute;bottom:0')+'<div class=y style=\"bottom:20px;height"
    ":30px\">'+y('bottom:-5px')+'</div></div>'),s(F+'<div style=\"padding:10px 0;margin:10px 0;height:80px;border:solid;box"
    "-sizing:border-box\">'+y('top:0;margin:20px 0')+'</div>'+L),s('<div class=\"w y\" style=\"top:0;left:0;height:20px\">'"
    "+y('left:5px')+'</div><div class=w>'+y('left:5px;float:right')+L+'</div>')],P=[[0,0],[7,20],[30,45],[60,75],[110,130],"
    "[200,250],[999,999]],R=function(e){var r=e.getBoundingClientRect();return [r.left,r.top,r.width,r.height].map(function"
    "(v){return +v.toFixed(1)})};var D=document.createElement('div');D.className='c';document.body.appendChild(D);T.forEach"
    "(function(h,i){D.innerHTML=h;var b=D.firstChild,o='';P.forEach(function(p){b.scrollLeft=p[0];b.scrollTop=p[1];o+=b.scr"
    "ollLeft+','+b.scrollTop+':'+[].map.call(b.querySelectorAll('.y,.y i'),function(e){return R(e)+','+e.offsetLeft+','+e.o"
    "ffsetTop}).join(' ')+'|'});fetch('/api/sty/r'+i+'?v='+encodeURIComponent(o+b.scrollWidth+','+b.scrollHeight))});D.inne"
    "rHTML=T[0]+T[14]+T[11]+'<div style=\"height:900px\"></div>'+y('top:20px','','z')+y('bottom:9px;margin-left:50px','','z"
    "')+'<div style=\"position:fixed;top:0;left:200px;height:200px\">'+y('top:30px;bottom:0','','z')+'</div>';var S=D.query"
    "SelectorAll('.s'),o='',H=function(x,y){var e=document.elementFromPoint(x,y);return e?e.className||e.nodeName:0};S[0].s"
    "crollTop=60;S[1].scrollTop=50;S[2].scrollTop=46;o=[H(5,5),H(5,15),H(5,35),H(5,105),H(5,125),H(45,107),H(15,208),H(15,2"
    "20)].join();var g=document.createRange(),q=D.querySelectorAll('.z');g.selectNodeContents(S[2].querySelector('span'));o"
    "+=' '+R(g)+' ';S[0].querySelector('.y').scrollIntoView();o+=S[0].scrollTop+','+S[1].scrollTop;S[0].scrollTop=0;S[0].qu"
    "erySelector('.y').scrollIntoView({block:'end'});o+=','+S[0].scrollTop;fetch('/api/sty/h?v='+encodeURIComponent(o));o='"
    "';D.style.height='2400px';[0,300,700,1200,9999].forEach(function(p){scrollTo(0,p);o+=scrollY+':'+[].map.call(q,functio"
    "n(e){return R(e)+','+e.offsetTop}).join(' ')+'|'});fetch('/api/sty/w?v='+encodeURIComponent(o));scrollTo(0,0);S[0].scr"
    "ollTop=45;new IntersectionObserver(function(l,b){b.disconnect();fetch('/api/sty/i?v='+encodeURIComponent(l.map(functio"
    "n(e){return R({getBoundingClientRect:function(){return e.boundingClientRect}})+','+e.intersectionRatio}).join(' ')))},"
    "{root:S[0]}).observe(S[0].querySelector('.y'));requestAnimationFrame(function(){setTimeout(function(){for(var o='',Y=1"
    ";Y<720;Y+=6){for(var X=2;X<100;X+=6){var v=paintedFramePixel(X,Y);o+=parseInt(v.substr(0,2),16)>200&&parseInt(v.substr"
    "(2,2),16)<90?'r':'.'}o+='/'}fetch('/api/sty/p?v='+o)},0)})"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
