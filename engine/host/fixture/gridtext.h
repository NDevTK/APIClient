/* The document of css-grid-1 §6 "Grid Items"' anonymous block container grid item: each text node's
   Range rectangles (CSSOM View §9) from its container's box, to a quarter pixel, and the container's height, as Chrome
   for Testing 159.0.8154.112 answers them.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GRIDTEXT_H
#define ENGINE_HOST_FIXTURE_GRIDTEXT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDTEXT[] =
    "<!doctype html><html><body><style>*{font:15px/20px Liberation Sans}body{margin:0}b{display:block;width:3"
    "0px;height:24px}i{display:block;width:30px;height:10px}</style><div id=d></div><script>"
    "function tx(s,h){var d=document.getElementById('d'),e,o,w,n,r,a=[],i,c;d.innerHTML='<div style=\"'+s+'\">'"
    "+h+'</div>';e=d.firstChild;o=e.getBoundingClientRect();w=document.createTreeWalker(e,4);while(n=w.nextNo"
    "de()){r=document.createRange();r.selectNodeContents(n);c=r.getClientRects();for(i=0;i<c.length;i++)a.pus"
    "h([c[i].left-o.left,c[i].top-o.top,c[i].width,c[i].height].map(function(v){return Math.round(v*4)/4}).jo"
    "in());if(!i)a.push('none')}a.push(Math.round(o.height*4)/4);return a.join(' ')}"
    "function ck(k,t){var b=[],i;for(i=0;i<t.length;i+=2)if(t[i]!==t[i+1])b.push(i/2+'@'+t[i]+'=>'+t[i+1]);fe"
    "tch('/api/gridtext/'+k+'?v='+(b.length?'BAD:'+b.join(';'):'OK'+t.length/2))}"
    "ck('auto',[tx('display:grid;width:200px;','one'),'0,1,25,17 20',tx('display:grid;width:200px;','one<b></"
    "b>two'),'0,1,25,17 0,45,23.25,17 64',tx('display:grid;width:200px;','<b></b> <b></b>'),'none 48',tx('dis"
    "play:grid;width:200px;grid-template-columns:auto auto;','one<b></b>two'),'0,1,25,17 0,25,23.25,17 44',tx"
    "('display:grid;width:200px;grid-template-columns:auto 1fr;','one<b></b>'),'0,1,25,17 24',tx('display:gri"
    "d;width:200px;grid-template-columns:1fr auto;gap:4px;','<b></b>one'),'175,1,25,17 24',tx('display:grid;w"
    "idth:200px;','a longer text that needs two lines here and more'),'0,1,184.25,17 0,21,132.5,17 40']);"
    "ck('align',[tx('display:grid;width:200px;height:50px;align-items:center;justify-items:center;','one'),'8"
    "7.5,16,25,17 50',tx('display:grid;width:200px;height:50px;align-items:end;justify-items:end;','one'),'17"
    "5,31,25,17 50',tx('display:grid;width:200px;height:50px;align-items:self-end;justify-items:self-end;','o"
    "ne'),'175,31,25,17 50',tx('display:grid;width:200px;height:50px;align-items:start;justify-items:start;',"
    "'one'),'0,1,25,17 50',tx('display:grid;width:200px;height:50px;align-items:stretch;justify-items:stretch"
    ";','one'),'0,1,25,17 50',tx('display:grid;width:200px;place-content:center;height:50px;','one'),'87.5,16"
    ",25,17 50',tx('display:grid;width:200px;text-align:center;','one'),'87.5,1,25,17 20']);"
    "ck('inline',[tx('display:inline-grid;','one<b></b>two'),'0,1,25,17 0,45,23.25,17 64',tx('display:inline-"
    "grid;place-items:center;width:40px;height:40px;','x'),'16.25,11,7.5,17 40',tx('width:200px;','x<span sty"
    "le=\"display:inline-grid\">in<b></b></span>'),'0,1,7.5,17 7.5,1,11.75,17 44']);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
