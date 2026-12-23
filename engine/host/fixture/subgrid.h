/* css-grid-2 §9 "Subgrids" (`subgrid`): the parent's tracks by what the subgrids in them hold and the rectangle of each box,
 * for subgridded columns, rows and both, with edges, gutters of their own, spans, clamped placements, names and areas of the
 * parent, a second level, alignment, bars, and boxes that are no subgrid (r); and what `subgrid` and its line names parse,
 * compute and serialize to, in the shorthands too (p, s). Chrome 159.0.8154.112's answers. One of test_forced.c's exploring
 * documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SUBGRID_H
#define ENGINE_HOST_FIXTURE_SUBGRID_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SUBGRID[] =
    "<!doctype html><html><head><style>body{margin:0;font:10px/10px \"DejaVu Sans Mono\"}.g{display:grid;width:300px;positi"
    "on:relative}.u{display:grid;grid-template-columns:subgrid}.v{display:grid;grid-template-rows:subgrid}.w{display:grid;g"
    "rid:subgrid/subgrid}p{margin:0}.g *{min-width:0}</style></head><body>"
    "<script>"
    "var g=function(c,t){return '<div class=g style=\"'+t+'\">'+c+'</div>'},u=function(c,t,k){return '<div class=\"'+(k||'u"
    "')+'\" style=\"'+(t||'')+'\">'+c+'</div>'},b=function(w,h,t){return '<p style=\"width:'+w+'px;height:'+(h||10)+'px;'+("
    "t||'')+'\"></p>'},x=function(t,s){return '<p style=\"'+(s||'')+'\">'+t+'</p>'};var A='grid-template-columns:auto auto "
    "auto;',F='grid-column:1/-1;',T=[g(u(x('a')+x('bbbb')+x('cc'),F)+u(x('aaaaaa')+x('b')+x('c'),F),A),g(u(x('a')+x('bbbb')"
    "+x('cc'),F)+u(x('aaaaaa')+x('b')+x('c'),F),A+'column-gap:10px'),g(u(b(40)+b(20),F),'grid-template-columns:max-content "
    "max-content 1fr'),g(u(b(40)+b(20),F),'grid-template-columns:1fr 2fr;gap:6px'),g(b(30)+u(b(40)+b(20),'grid-column:2/4')"
    "+b(10)+b(80)+b(5),'grid-template-columns:repeat(3,max-content)'),g(u(b(40)+b(20)+b(10),F+'padding:0 7px'),'grid-templa"
    "te-columns:repeat(3,max-content)'),g(u(b(40)+b(20)+b(10),F+'margin:0 4px 0 9px;border:solid;border-width:1px 2px 3px 5"
    "px;padding:1px 6px'),'grid-template-columns:repeat(3,max-content)'),g(u(b(40)+b(20)+b(10),F),'grid-template-columns:re"
    "peat(3,max-content);gap:20px'),g(u(b(40)+b(20)+b(10),F+'column-gap:0'),'grid-template-columns:repeat(3,max-content);co"
    "lumn-gap:20px'),g(u(b(40)+b(20)+b(10),F+'column-gap:30px'),'grid-template-columns:repeat(3,max-content);column-gap:20p"
    "x'),g(u(x('a')+x('b')+x('c'),F+'column-gap:0'),'grid-template-columns:repeat(3,1fr);column-gap:20px'),g(u(b(90,10,'gri"
    "d-column:span 2')+b(10),F),'grid-template-columns:repeat(3,max-content)'),g(u(b(90,10,'grid-column:span 2')+b(10),F+'p"
    "adding:0 5px'),A),g(u(b(40)+b(20)+b(10)+b(50),F),'grid-template-columns:repeat(3,max-content)'),g(u(b(40,10,'grid-colu"
    "mn:2/9')+b(20,10,'grid-column:7')+b(10,10,'grid-column:-2'),F),'grid-template-columns:repeat(3,max-content)'),g(u(u(b("
    "40)+b(20)+b(10),F+'padding:0 3px')+b(60),F+'padding:0 5px'),'grid-template-columns:repeat(3,max-content)'),g(u(b(40),'"
    "')+b(9)+b(5),'grid-template-columns:repeat(3,max-content)'),g(u(b(40)+b(5)+b(7),'grid-column:span 3')+b(9),'grid-templ"
    "ate-columns:repeat(3,max-content)'),g(u(b(40)+b(5)+b(7),'grid-template-columns:subgrid [a] [b] [c]')+b(9),'grid-templa"
    "te-columns:repeat(3,max-content)'),g(u(b(40,10,'grid-column:c')+b(5,10,'grid-column:a/c')+b(7,10,'grid-column:x'),F+'g"
    "rid-template-columns:subgrid [a] [b] [c]'),'grid-template-columns:[p] 50px [x] 40px [y] 30px [z]'),g(u(b(4,10,'grid-ar"
    "ea:m')+b(5,10,'grid-column:m-start')+b(7,10,'grid-column:n'),'grid-column:2/5'),'grid-template-columns:20px 30px 40px "
    "50px;grid-template-areas:\"n m m q\"'),g(u(b(10,30)+b(10,5)+b(10,50),'grid-row:1/4','v')+b(9,20)+b(9,7),'grid-auto-flo"
    "w:column;grid-template:auto auto auto/50px 60px'),g(u(b(10,30)+b(10,5)+b(10,50),'grid-row:1/4;padding:3px 0;margin:2px"
    " 0 5px','v')+b(9,20)+b(9,7),'grid-auto-flow:column;grid-template:auto auto auto/50px 60px;row-gap:4px'),g([1,2,3].map("
    "function(i){return u(x('aaaa bbbb cccc '.repeat(i))+b(10,5*i)+b(9,10-i),'grid-row:span 3','v')}).join(''),'grid-templa"
    "te-columns:50px 80px 40px;gap:5px'),g(u(b(40,20)+b(20,30)+b(10,5)+b(60,9),'grid-area:1/1/3/3','w'),'grid-template:auto"
    " auto auto/auto auto auto;justify-content:start'),g(u(b(40,20)+b(20,30)+b(10,5)+b(60,9),'grid-area:1/2/3/4;padding:3px"
    " 5px;border:1px solid','w')+b(8,70),'grid-template:auto auto auto/auto auto auto;justify-content:start;gap:4px 6px'),g"
    "(u(x('a a a a a')+x('b b b b b'),F),'grid-template-columns:20px 1fr'),g(u(x('a','justify-self:end')+x('b','justify-sel"
    "f:center'),F+'justify-items:start'),'grid-template-columns:100px 1fr;gap:8px'),g(u(b(10)+b(20),F+'width:50px;justify-s"
    "elf:start;height:44px;align-items:end'),'grid-template-columns:100px 1fr'),g(u(b(10)+b(20),F+'justify-content:end'),'g"
    "rid-template-columns:50px 60px;justify-content:space-between'),g(u(b(10)+b(20),F+'overflow:auto;height:40px')+b(5),'gr"
    "id-template-columns:max-content max-content'),g(u(b(10)+b(20)+b(5,200),F+'overflow:auto;height:40px')+b(5),'grid-templ"
    "ate-columns:max-content max-content'),g(u(b(10)+b(20),F+'position:absolute'),'grid-template-columns:50px 60px'),g(u(b("
    "10)+b(20),F+'contain:layout'),'grid-template-columns:50px 60px'),u(b(10)+b(20),'width:200px'),g(u('',F+'padding:4px 9p"
    "x')+b(3)+b(4),'grid-template-columns:max-content max-content'),g(u('text'+b(8),F),'grid-template-columns:max-content m"
    "ax-content'),g(u(b(20)+b(30),F+'grid-auto-rows:25px;row-gap:3px')+b(5),'grid-template-columns:minmax(0,auto) auto;grid"
    "-auto-rows:min-content'),g(u(b(20)+b(30),'')+b(5),'grid-template-columns:repeat(auto-fill,40px)'),g(u(b(20,10,'grid-co"
    "lumn:2')+b(30,10,'grid-column:1/3'),F+'padding:0 25px'),'grid-template-columns:5px auto auto 5px'),g(u('<div style=\"g"
    "rid-column:2/4;display:flex\"><p style=\"flex:1;height:5px\"></p></div>',F),'grid-template-columns:repeat(4,1fr);gap:4"
    "px'),g(u(x('aa')+x('b'),F)+u(x('a')+x('bbbbbb'),F),'width:max-content;grid-template-columns:auto auto;gap:3px'),g(u(x("
    "'aa')+x('b'),F)+u(x('a')+x('bbb bbb'),F),'width:min-content;grid-template-columns:auto auto;gap:3px')];var D=document."
    "createElement('div');D.style.width='400px';document.body.appendChild(D);var P=function(e){var b=e.getBoundingClientRec"
    "t(),d=D.getBoundingClientRect();return [b.left-d.left,b.top-d.top,b.width,b.height].map(function(v){return +v.toFixed("
    "2)})+''};T.forEach(function(t,i){D.innerHTML=t;var e=D.firstChild,c=getComputedStyle(e);fetch('/api/sub/r'+i+'?v='+enc"
    "odeURIComponent([c.gridTemplateColumns,c.gridTemplateRows].join('/')+' '+[].map.call(D.querySelectorAll('*'),P).join('"
    " ')))});D.innerHTML=g(u('',''),'grid-template-columns:repeat(4,10px);grid-template-rows:5px 6px');var e=D.firstChild.f"
    "irstChild,y=e.style,o=[];['subgrid','subgrid [a]','SUBGRID [a b] [] [c]','subgrid repeat(2,[a] [b])','subgrid [a] repe"
    "at(auto-fill,[b]) [c]','subgrid repeat(auto-fit,[b])','subgrid repeat(auto-fill,[b]) repeat(auto-fill,[c])','subgrid 1"
    "0px','subgrid none','[a] subgrid','subgrid [span]','subgrid repeat(3,[a] [b c]) [d]','subgrid []','inherit'].forEach(f"
    "unction(v){y.gridTemplateColumns='';y.gridTemplateColumns=v;y.gridColumn='span 4';o.push(y.gridTemplateColumns+'='+get"
    "ComputedStyle(e).gridTemplateColumns);y.gridColumn='';o.push(getComputedStyle(e).gridTemplateColumns)});fetch('/api/su"
    "b/p?v='+encodeURIComponent(o.join('|')));y.cssText='grid:subgrid/subgrid';o=[y.gridTemplate,y.grid,y.gridTemplateRows,"
    "getComputedStyle(e).gridTemplate];y.cssText='grid-template:subgrid [a] / 10px auto';o.push(y.gridTemplate,y.gridTempla"
    "teColumns);y.cssText='grid-template:\"a b\" / subgrid';o.push(y.gridTemplate);y.cssText='position:absolute';y.gridTemp"
    "lateColumns='subgrid [a]';o.push(getComputedStyle(e).gridTemplateColumns);y.cssText='display:block';y.gridTemplateColu"
    "mns='subgrid [a]';o.push(getComputedStyle(e).gridTemplateColumns,CSS.supports('grid-template-columns','subgrid'),CSS.s"
    "upports('grid-template-rows:subgrid [a]'));fetch('/api/sub/s?v='+encodeURIComponent(o.join('|')));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
