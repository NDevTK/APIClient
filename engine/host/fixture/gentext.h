/* The document of a flex or grid container whose content is a generated box's own text (css-flexbox-1 §4 "Flex Items",
   css-grid-1 §6 "Grid Items"): the box of an element whose ::before is that container, and of an item beside a ::before
   whose text css-display-3 §2.5 splices into the element's own sequence, to a quarter pixel, as Chrome for Testing
   159.0.8154.112 answers them.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GENTEXT_H
#define ENGINE_HOST_FIXTURE_GENTEXT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GENTEXT[] =
    "<!doctype html><html><body><style>*{font:15px/20px Liberation Sans}body{margin:0}</style><style id=s></s"
    "tyle><div id=d></div><script>function sz(b,h,t){var d=document.getElementById('d'),s=document.getElement"
    "ById('s'),r,e,q;s.textContent='#d::before{content:\"'+t+'\";'+b+'}';d.style.cssText='float:left;'+h;d.in"
    "nerHTML=h?'zz<b>q</b>':'';r=d.getBoundingClientRect();q=h?d.lastChild.getBoundingClientRect():{left:0,to"
    "p:0};e=getComputedStyle(d,'::before');function n(v){return Math.round(parseFloat(v)*4)/4}return [n(r.wid"
    "th),n(r.height),n(q.left-(h?r.left:0)),n(q.top-(h?r.top:0)),e.width=='auto'?'a':n(e.width),e.height=='au"
    "to'?'a':n(e.height)].join()}function ck(k,t){var b=[],i,g;for(i=0;i<t.length;i++){g=sz(t[i][0],t[i][1],t"
    "[i][2]);if(g!==t[i][3])b.push(i+'@'+g+'=>'+t[i][3])}fetch('/api/gentext/'+k+'?v='+(b.length?'BAD:'+b.joi"
    "n(';'):'OK'+t.length))}ck('size',[['display:flex','','hello wide','66.75,20,0,0,66.75,20'],['display:inl"
    "ine-flex','','hello wide','66.75,20,0,0,66.75,20'],['display:grid','','hello wide','66.75,20,0,0,66.75,2"
    "0'],['display:inline-grid','','hello wide','66.75,20,0,0,66.75,20'],['display:flex','',' ','0,0,0,0,0,0'"
    "],['display:flex;width:30px;height:10px','','','30,10,0,0,30,10'],['display:grid;width:30px;height:10px'"
    ",'','','30,10,0,0,30,10']]);ck('lines',[['display:flex;flex-wrap:wrap;width:50px','','aa bb cc dd','50,4"
    "0,0,0,50,40'],['display:grid;width:50px','','aa bb cc dd','50,40,0,0,50,40'],['display:flex;flex-directi"
    "on:column;align-items:flex-end;width:50px','','aa bb cc dd','50,40,0,0,50,40'],['display:flex;justify-co"
    "ntent:center;align-items:center;width:90px;height:60px','','hello wide','90,60,0,0,90,60'],['display:gri"
    "d;place-items:center;width:90px;height:60px','','hello wide','90,60,0,0,90,60'],['display:inline-flex;fl"
    "ex-direction:column','','aa bb','37.5,20,0,0,37.5,20']]);ck('baseline',[['display:inline-flex;flex-direc"
    "tion:column;justify-content:flex-end;height:60px','display:block','xy','38.25,60,30,41,15,60'],['display"
    ":inline-flex;align-items:center;height:60px','display:block','xy','38.25,60,30,21,15,60'],['display:inli"
    "ne-flex;align-items:baseline;height:60px;font-size:30px','display:block','xy','53.25,60,45,6,30,60'],['d"
    "isplay:inline-grid;align-items:end;height:60px','display:block','xy','38.25,60,30,41,15,60'],['display:f"
    "lex;align-items:flex-end;height:60px','display:inline-flex;align-items:baseline','xy','38.25,60,30,40,15"
    ",60'],['display:contents','display:inline-flex;flex-direction:column','xy','30,40,0,20,a,a']]);ck('besid"
    "e',[['display:contents','display:flex','xy','38.25,20,30,0,a,a'],['display:contents','display:grid','xy'"
    ",'30,40,0,20,a,a'],['display:flex','display:flex','xy','38.25,20,30,0,15,20'],['display:contents','displ"
    "ay:flex;flex-direction:column',' ','15,40,0,20,a,a']]);</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
