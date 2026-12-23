/* css-logical-1 §4.5's flow-relative borders and §4.6's corner radii: each longhand and shorthand as the page reads it back
   and the physical side it gives (s rows), the pair's cascade with the physical names under three writing modes and
   directions (m rows), and the box laid out with them. Chrome 159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLOWBORDER_H
#define ENGINE_HOST_FIXTURE_FLOWBORDER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLOWBORDER[] =
    "<!doctype html><html><body><div id=d></div>"
    "<script>"
    "var N=0,q=function(k,v){fetch('/api/lbd/'+k+'?v='+encodeURIComponent(v))};[['border-inline','1px solid red'],['border-"
    "inline','solid'],['border-inline','2px'],['border-inline','red thick'],['border-inline','1px solid red blue'],['border"
    "-block-start','calc(1px + 1px) dashed rgb(1 2 3)'],['border-block-end','none'],['border-inline-end','THICK DOTTED Red'"
    "],['border-block-width','1px 2px'],['border-block-width','thin'],['border-block-width','-1px'],['border-inline-style',"
    "'solid dashed'],['border-inline-style','solid solid'],['border-inline-color','red'],['border-inline-color','red #0F0']"
    ",['border-inline-color','currentColor transparent'],['border-block-color','rgb(calc(1) 2 3) var(--x,blue)'],['border-b"
    "lock-start-width','5px'],['border-block-start-style','DOTTED'],['border-block-start-color','#abc'],['border-block-star"
    "t-color','foo'],['border-inline','inherit'],['border-inline','var(--b,1px solid red)'],['border-block','hsl(0 100% 50%"
    ") 0 groove'],['border-inline-start','1px solid'],['border-block-end-color','light-dark(red,blue)'],['border-inline-end"
    "-width','0'],['border-inline-end-width','calc(1px*2)']].forEach(function(r,i){d.style.cssText='';d.style.setProperty(r"
    "[0],r[1]);var c=getComputedStyle(d);q('s'+i,d.style.cssText+'|'+d.style.getPropertyValue(r[0])+'|'+['top','right','bot"
    "tom','left'].map(function(s){return [c['border-'+s+'-width'],c['border-'+s+'-style'],c['border-'+s+'-color']].join(' '"
    ")}).join('|')+'|'+c.getPropertyValue(r[0]))});[['border-inline-width:1px 2px;border-inline-style:solid;border-inline-c"
    "olor:red',0],['border-inline:1px solid red;border-inline-end-width:3px',0],['border:1px solid red;border-inline-start:"
    "0',0],['border-inline-start:3px solid red;border-left:0',0],['border-left:0;border-inline-start:3px solid red',0],['bo"
    "rder-inline-start:3px solid red',1],['border-inline:3px solid red',2],['border-block-start:3px solid red;border-inline"
    "-start:1px dotted blue',2],['border-start-start-radius:5px',0],['border-start-end-radius:5px 6px',0],['border-end-star"
    "t-radius:5px',0],['border-end-end-radius:5px',0],['border-start-start-radius:5px;border-end-end-radius:7px',1],['borde"
    "r-start-start-radius:5px 6px;border-start-end-radius:7px;border-end-start-radius:8px;border-end-end-radius:9px',2],['b"
    "order-radius:1px;border-start-start-radius:5px',0],['border-start-start-radius:5px;border-radius:1px',0],['border-star"
    "t-start-radius:calc(1px + 10%) 2px',0],['border-start-start-radius:-1px',0],['border-start-start-radius:3px 3px',0]].f"
    "orEach(function(r,i){d.style.cssText=r[0]+(r[1]==1?';direction:rtl':r[1]==2?';writing-mode:vertical-rl;display:none':'"
    "');var c=getComputedStyle(d);q('m'+i,d.style.cssText+'|'+['top','right','bottom','left'].map(function(s){return [c['bo"
    "rder-'+s+'-width'],c['border-'+s+'-style'],c['border-'+s+'-color']].join(' ')}).join('|')+'|'+['top-left','top-right',"
    "'bottom-right','bottom-left','start-start','start-end','end-end','end-start'].map(function(s){return c['border-'+s+'-r"
    "adius']}).join(','))});d.style.cssText='width:50px;height:20px;border-inline:4px solid;border-block-start:7px solid;pa"
    "dding:0';q('sh',(d.style.cssText='padding:1vw 2px;margin:3px 1em;border:1.5px solid;border-radius:1vw 2px',getComputed"
    "Style(d).padding+'|'+getComputedStyle(d).margin+'|'+getComputedStyle(d).border+'|'+getComputedStyle(d).borderRadius));"
    "d.style.cssText='width:50px;height:20px;border-inline:4px solid;border-block-start:7px solid;padding:0';q('box',d.offs"
    "etWidth+','+d.offsetHeight+','+d.clientLeft+','+d.clientTop);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
