/* The multicol document: css-multicol-2 §4's `columns` and its longhands, §7.1's `column-span` and §8.1's `column-fill`
   as Chrome for Testing 159.0.8154.112 parses, serializes and computes them, each group comparing its values against
   Chrome's, and §3's multicol container keeping its child's margin inside it.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_MULTICOL_H
#define ENGINE_HOST_FIXTURE_MULTICOL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MULTICOL[] =
    "<!doctype html><html><body><script>"
    "var L=['width','count','height','wrap'];function mc(p,v){var e=document.createElement('div'),s=e.style,o"
    ";document.body.appendChild(e);s.cssText=p+':'+v;o=[s.getPropertyValue(p),getComputedStyle(e).getProperty"
    "Value(p),s.length];if(p=='columns')o.push(L.map(function(x){return s.getPropertyValue('column-'+x)}).joi"
    "n());e.remove();return o.join('|')}"
    "function ck(k,p,t){var b=[],i;for(i=0;i<t.length;i+=2){var g=mc(p,t[i]);if(g!==t[i+1])b.push(t[i]+'=>'+g"
    ")}fetch('/api/mc/'+k+'?v='+(b.length?'BAD:'+b.join(';'):'OK'+t.length/2))}"
    "ck('count','column-count',['auto','auto|auto|1','3','3|3|1','0','|auto|0','1.5','|auto|0','calc(2.6)','c"
    "alc(2.6)|3|1','calc(-3)','calc(-3)|1|1','AUTO','auto|auto|1','inherit','inherit|auto|1','2 3','|auto|0',"
    "'2px','|auto|0']);"
    "ck('width','column-width',['auto','auto|auto|1','0','0px|0px|1','-1px','|auto|0','1em','1em|16px|1','cal"
    "c(1px + 1em)','calc(1em + 1px)|17px|1','calc(-5px)','calc(-5px)|0px|1','10%','|auto|0','thin','|auto|0']"
    ");"
    "ck('height','column-height',['auto','auto|auto|1','10px','10px|10px|1','5%','|auto|0','-1px','|auto|0'])"
    ";"
    "ck('wrap','column-wrap',['auto','auto|auto|1','wrap','wrap|wrap|1','nowrap','nowrap|nowrap|1','x','|auto"
    "|0']);"
    "ck('span','column-span',['none','none|none|1','all','all|all|1','2','|none|0']);"
    "ck('fill','column-fill',['balance','balance|balance|1','auto','auto|auto|1','balance-all','|balance|0'])"
    ";"
    "ck('columns','columns',['auto auto','auto|auto|4|auto,auto,auto,auto','2','2|2|4|auto,2,auto,auto','10px"
    "','10px|10px|4|10px,auto,auto,auto','2 10px','10px 2|10px 2|4|10px,2,auto,auto','auto 2','2|2|4|auto,2,a"
    "uto,auto','auto auto auto','|auto|0|,,,','2 2','|auto|0|,,,','inherit','inherit|auto|4|inherit,inherit,i"
    "nherit,inherit','10px 10px','|auto|0|,,,','2 10px / 5px','10px 2 / 5px|10px 2 / 5px|4|10px,2,5px,auto','"
    "auto / auto','auto|auto|4|auto,auto,auto,auto','2 / 5px nowrap','|auto|0|,,,','calc(10px) calc(3)','calc"
    "(10px) calc(3)|10px 3|4|calc(10px),calc(3),auto,auto','0','0px|0px|4|0px,auto,auto,auto','10%','|auto|0|"
    ",,,','2 auto / 50px','2 / 50px|2 / 50px|4|auto,2,50px,auto','','|auto|0|,,,','2;column-height:5px','2 / "
    "5px|2 / 5px|4|auto,2,5px,auto','2;column-width:inherit','|2|4|inherit,2,auto,auto','2;column-width:initi"
    "al','initial 2|2|4|initial,2,auto,auto','2;column-wrap:wrap','2|2|4|auto,2,auto,wrap','initial;column-wi"
    "dth:2px','2px initial / initial|2px|4|2px,initial,initial,initial']);"
    "var d=document.createElement('div');d.innerHTML='<div style=\"height:10px;margin:7px 0\"></div>';"
    "document.body.appendChild(d);var a=d.offsetHeight;d.style.columnCount='1';"
    "fetch('/api/mc/context?v='+a+'_'+d.offsetHeight);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
