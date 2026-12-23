/* The document of css-fonts-4 §2.4's `font-style` over the installed families and `local()` faces, and §2.8.2's
   `font-synthesis-style`: the italic faces' advances in the elements HTML §15.3 makes italic, in a canvas, and in
   characters an italic face lacks; and the painted stem of an `l` in each of them, whose middle near its top and near
   its foot is black and whose foot's column near the top is white where it leans. Chrome 159.0.8154.112's values under the oracle fontconfig.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FONTSTYLE_H
#define ENGINE_HOST_FIXTURE_FONTSTYLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FONTSTYLE[] =
    "<!doctype html><html><head><meta charset=utf-8><style>@font-face{font-family:LR;src:local(\"DejaVu Sans\")}@font-face{font"
    "-family:LI;font-style:italic;src:local(\"DejaVu Sans\")}@font-face{font-family:LN;src:local(\"Liberation Sans Italic\")}@fon"
    "t-face{font-family:LO;font-style:oblique 5deg 13deg;src:local(\"DejaVu Sans\")}body{margin:0;background:#fff;color:#000}#g"
    "{position:absolute;left:0;top:0;width:1100px;height:300px;background:#fff}#g span{position:absolute;font-size:100px;line"
    "-height:120px;height:120px;white-space:pre}</style></head><body><div id=g></div><div id=w style=\"position:absolute;top:7"
    "00px;font-size:40px;white-space:pre\"></div>"
    "<script>"
    "var D=document,U='/api/fst/',o=[],P='font-family:',I=';font-style:italic',G=[P+'serif'+I,P+'serif;font-weight:700'+I,P+'"
    "sans-serif'+I,P+'sans-serif;font-style:oblique 1deg',P+'sans-serif;font-style:oblique -14deg',P+'monospace'+I,P+'monospa"
    "ce;font-weight:700'+I,P+'system-ui'+I,P+'system-ui;font-weight:700'+I,P+'system-ui;font-style:oblique',P+'system-ui;font"
    "-style:oblique 40deg',P+'system-ui;font-synthesis-style:none'+I,P+'system-ui;font-synthesis:weight'+I,P+'sans-serif;font"
    "-synthesis-style:none'+I,P+'LR'+I,P+'LR;font-synthesis:none'+I,P+'LR;font-style:oblique 40deg',P+'LI'+I,P+'LI',P+'LN',P+"
    "'LN'+I,P+'LO'+I];G.forEach(function(s,i){var e=D.createElement('span');e.style.cssText=s+';left:'+(i%11*90+20)+'px;top:'"
    "+(i/11|0)*130+'px';e.textContent='l';g.appendChild(e)});function say(k){fetch(U+k+'?v='+encodeURIComponent(o.join('|')))"
    ";o=[]}[['em','af quick'],['i','af quick'],['cite','af quick'],['dfn','af quick'],['var','af quick'],['address','af quick"
    "'],['b','af <i>quick</i>'],['code','<em>af quick</em>'],['span style=\"font:italic 40px system-ui\"','af quick'],['span st"
    "yle=\"font:italic 40px sans-serif\"','ɐf‱'],['span style=\"font:italic bold 40px serif\"','ɐf‱']].forEach(function(p){w.inne"
    "rHTML='<'+p[0]+'>'+p[1]+'</'+p[0].split(' ')[0]+'>';var e=w.firstChild;e.style.display='inline-block';o.push(getComputed"
    "Style(e).fontStyle+' '+Math.round(e.getBoundingClientRect().width))});w.textContent='';say('width');var C=D.createElemen"
    "t('canvas').getContext('2d');['italic 40px serif','italic 700 40px sans-serif','italic 40px monospace','oblique 40px sys"
    "tem-ui'].forEach(function(f){C.font=f;o.push(Math.round(C.measureText('af quick').width*10)/10)});say('canvas');onload=f"
    "unction(){requestAnimationFrame(function(){setTimeout(function(){'39,36 31,82 31,36 129,36 121,82 217,36 208,82 208,36 3"
    "07,36 298,82 298,36 391,36 391,82 391,36 503,36 494,82 494,36 591,36 584,82 678,36 667,82 667,36 771,36 760,82 760,36 85"
    "8,36 847,82 847,36 934,36 934,82 934,36 34,166 34,212 34,166 124,166 124,212 124,166 217,166 208,212 208,166 318,166 307"
    ",212 307,166 394,166 394,212 394,166 498,166 487,212 487,166 574,166 574,212 574,166 664,166 664,212 664,166 757,166 748"
    ",212 748,166 847,166 838,212 838,166 948,166 937,212 937,166'.split(' ').forEach(function(t){var v=t.split(',');o.push(p"
    "aintedFramePixel(+v[0],+v[1]))});say('lean')},0)})};"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
