/* The document of css-flexbox-1 §4 "Flex Items"' anonymous block container flex item: each text node's
   Range rectangles (CSSOM View §9) from its container's box, to a quarter pixel, and the container's height, as Chrome
   for Testing 159.0.8154.112 answers them.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLEXTEXT_H
#define ENGINE_HOST_FIXTURE_FLEXTEXT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLEXTEXT[] =
    "<!doctype html><html><body><style>*{font:15px/20px Liberation Sans}body{margin:0}b{display:block;width:3"
    "0px;height:24px}i{display:block;width:30px;height:10px}</style><div id=d></div><script>"
    "function tx(s,h){var d=document.getElementById('d'),e,o,w,n,r,a=[],i,c;d.innerHTML='<div style=\"'+s+'\">'"
    "+h+'</div>';e=d.firstChild;o=e.getBoundingClientRect();w=document.createTreeWalker(e,4);while(n=w.nextNo"
    "de()){r=document.createRange();r.selectNodeContents(n);c=r.getClientRects();for(i=0;i<c.length;i++)a.pus"
    "h([c[i].left-o.left,c[i].top-o.top,c[i].width,c[i].height].map(function(v){return Math.round(v*4)/4}).jo"
    "in());if(!i)a.push('none')}a.push(Math.round(o.height*4)/4);return a.join(' ')}"
    "function ck(k,t){var b=[],i;for(i=0;i<t.length;i+=2)if(t[i]!==t[i+1])b.push(i/2+'@'+t[i]+'=>'+t[i+1]);fe"
    "tch('/api/flextext/'+k+'?v='+(b.length?'BAD:'+b.join(';'):'OK'+t.length/2))}"
    "ck('row',[tx('display:flex;width:200px;','one'),'0,1,25,17 20',tx('display:flex;width:200px;','one<b></b"
    ">'),'0,1,25,17 24',tx('display:flex;width:200px;','<b></b>one<b></b>two'),'30,1,25,17 85,1,23.25,17 24',"
    "tx('display:flex;width:200px;','<b></b> <b></b>'),'none 24',tx('display:flex;width:200px;flex-direction:"
    "row-reverse;','one<b></b>two'),'175,1,25,17 121.75,1,23.25,17 24',tx('display:flex;width:200px;column-ga"
    "p:7px;','one<b></b>two'),'0,1,25,17 69,1,23.25,17 24',tx('display:flex;width:200px;','<b></b>a longer te"
    "xt that needs two lines here'),'21.25,1,156.75,17 21.25,21,92.5,17 40',tx('display:flex;width:200px;','<"
    "span style=\"display:contents\">in</span><b></b>'),'0,1,11.75,17 24']);"
    "ck('main',[tx('display:flex;width:200px;justify-content:center;','one<b></b>'),'72.5,1,25,17 24',tx('dis"
    "play:flex;width:200px;justify-content:space-between;','one<b></b>two'),'0,1,25,17 176.75,1,23.25,17 24',"
    "tx('display:flex;width:200px;justify-content:flex-end;','one'),'175,1,25,17 20',tx('display:flex;width:2"
    "00px;','one<b style=\"margin-left:auto\"></b>two'),'0,1,25,17 176.75,1,23.25,17 24']);"
    "ck('cross',[tx('display:flex;width:200px;height:50px;align-items:center;','one<b></b><i>x</i>'),'0,16,25"
    ",17 55,21,7.5,17 50',tx('display:flex;width:200px;height:50px;align-items:flex-end;','one<b></b><i>x</i>"
    "'),'0,31,25,17 55,41,7.5,17 50',tx('display:flex;width:200px;height:50px;align-items:start;','one<b></b>"
    "<i>x</i>'),'0,1,25,17 55,1,7.5,17 50',tx('display:flex;width:200px;height:50px;align-items:end;','one<b>"
    "</b><i>x</i>'),'0,31,25,17 55,41,7.5,17 50',tx('display:flex;width:200px;height:50px;align-items:self-st"
    "art;','one<b></b><i>x</i>'),'0,1,25,17 55,1,7.5,17 50',tx('display:flex;width:200px;height:50px;align-it"
    "ems:self-end;','one<b></b><i>x</i>'),'0,31,25,17 55,41,7.5,17 50',tx('display:flex;width:200px;height:50"
    "px;align-items:baseline;','one<b></b><i>x</i>'),'0,10,25,17 55,10,7.5,17 50',tx('display:flex;width:200p"
    "x;height:50px;align-items:last baseline;','one<b></b><i>x</i>'),'0,31,25,17 55,31,7.5,17 50',tx('display"
    ":flex;width:200px;height:50px;align-items:normal;','one<b></b><i>x</i>'),'0,1,25,17 55,1,7.5,17 50',tx('"
    "display:flex;width:200px;height:50px;flex-wrap:wrap-reverse;align-items:self-start;','one<b></b>'),'0,1,"
    "25,17 50']);"
    "ck('column',[tx('display:flex;width:200px;flex-direction:column;','one<b></b>two'),'0,1,25,17 0,45,23.25"
    ",17 64',tx('display:flex;width:200px;flex-direction:column;align-items:center;','one<b></b>two'),'87.5,1"
    ",25,17 88.25,45,23.25,17 64',tx('display:flex;width:200px;flex-direction:column;align-items:flex-end;','"
    "one<b></b>two'),'175,1,25,17 176.75,45,23.25,17 64',tx('display:flex;width:200px;flex-direction:column;a"
    "lign-items:self-end;','one<b></b>two'),'175,1,25,17 176.75,45,23.25,17 64',tx('display:flex;width:200px;"
    "flex-direction:column;align-items:baseline;','one<b></b>two'),'0,1,25,17 0,45,23.25,17 64',tx('display:f"
    "lex;width:200px;flex-direction:column;align-items:stretch;','one<b></b>two'),'0,1,25,17 0,45,23.25,17 64"
    "',tx('display:flex;width:200px;flex-direction:column-reverse;','one<b></b>two'),'0,45,25,17 0,1,23.25,17"
    " 64',tx('display:flex;width:200px;flex-direction:column;text-align:center;','one<b></b>'),'87.5,1,25,17 "
    "44',tx('display:flex;width:200px;flex-direction:column;align-items:center;','a longer text that needs tw"
    "o lines here'),'0,1,184.25,17 0,21,65,17 40',tx('display:flex;width:200px;flex-direction:column;height:8"
    "0px;justify-content:center;row-gap:5px;','one<b></b>two'),'0,4,25,17 0,58,23.25,17 80']);"
    "ck('wrap',[tx('display:flex;width:200px;flex-wrap:wrap;','one<b style=\"width:180px\"></b>two'),'0,1,25,17"
    " 0,45,23.25,17 64',tx('display:flex;width:200px;flex-flow:column wrap;height:50px;','one<b></b>two'),'0,"
    "1,25,17 103.25,1,23.25,17 50',tx('display:flex;width:200px;flex-flow:column wrap;height:50px;align-items"
    ":center;','one<b></b>two'),'39.25,1,25,17 140,1,23.25,17 50']);"
    "ck('inline',[tx('display:inline-flex;','one<b></b>two'),'0,1,25,17 55,1,23.25,17 24',tx('display:inline-"
    "flex;align-items:center;padding:3px 5px;border:1px solid;','<i></i>go'),'36,5,16.75,17 28',tx('width:200"
    "px;','x<span style=\"display:inline-flex\">in<b></b></span>'),'0,1,7.5,17 7.5,1,11.75,17 24']);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
