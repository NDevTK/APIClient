/* What css-transforms-1 §2 "The Transform Rendering Model" and css-transforms-2 §4 lay on a plane of its own, painted through its
 * matrix: boxes with borders, text, clips, scrolling, shadows, gradients, filters, positioned and nested transformed content and
 * an inline svg, rotated, scaled, mirrored, skewed and seen in perspective. Each row is a cell of 96px by 96px sampled every
 * 6px in Chrome 159.0.8154.112, a letter for a colour and `~` for a mixed one or one beside an antialiased edge there (the bits
 * of M), where a rasterizer is free.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_TRANSFORMPAINT_H
#define ENGINE_HOST_FIXTURE_TRANSFORMPAINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TRANSFORMPAINT[] =
    "<!doctype html><html><head><style>body{margin:0}.c{position:absolute;width:96px;height:96px;background:#fff;overflow:h"
    "idden}.b{position:absolute;left:28px;top:36px;width:32px;height:16px;border:4px solid #00f;border-left:8px solid #f00;"
    "background:#ff0;box-sizing:content-box;font:16px/16px \"DejaVu Sans Mono\";color:#000}.k{display:block;width:16px;heig"
    "ht:8px;background:#0f0}</style></head><body>"
    "<script>"
    "var B='\\u2588',K='<i class=k></i>',b=function(t,s,h){return '<div class=b style=\"transform:'+t+';'+(s||'')+'\">'+(h="
    "=null?K:h)+'</div>'},n=function(t,s,h){return '<div style=\"position:absolute;'+t+';'+(s||'')+'\">'+h+'</div>'},C=[b('"
    "rotate(90deg)'),b('scale(1.5)'),b('scaleX(-1)'),b('rotate(180deg)'),b('rotate(45deg)'),b('skewX(30deg)'),b('scale(2,.5"
    ")'),b('rotate(90deg)','transform-origin:0 0'),b('rotate(30deg) translate(50%,10px)'),b('scale(1.5)','','<b class=b sty"
    "le=\"left:0;top:0;width:8px;height:8px;transform:rotate(90deg)\"></b>'),b('rotate(90deg)','opacity:.5'),b('rotate(90de"
    "g)','overflow:hidden','<i class=k style=\"width:80px\"></i>'),b('rotate(45deg)','border-radius:16px;overflow:hidden','"
    "<i class=k style=\"height:40px;width:40px\"></i>'),b('rotate(0deg)','','<i class=k style=\"transform:rotate(90deg)\"><"
    "/i>'),b('scale(0)'),b('rotateY(90deg)'),b('scale(2)','border:0;color:#f00',B),b('rotate(90deg)','border:0',B+' '),b('r"
    "otateY(60deg)'),n('perspective:80px;left:0;top:0;width:96px;height:96px','',b('rotateY(45deg)')),b('matrix(0,1,-1,0,0,"
    "0)','background:linear-gradient(90deg,#0f0 50%,#f0f 50%)',''),b('scale(1.5)','height:12px;overflow:hidden','<i class=k"
    "></i><i class=k style=\"background:#f0f\"></i><i class=k></i>'),b('rotate(90deg)','box-shadow:0 0 0 4px #f0f'),b('rota"
    "te(90deg)','clip-path:inset(0 50% 0 0)'),b('scale(-1)','filter:invert(1)'),n('left:20px;top:20px;width:40px;height:40p"
    "x;overflow:hidden;background:#0ff','',b('rotate(45deg)','left:0;top:0')),n('left:30px;top:30px;font:16px/20px \"DejaVu"
    " Sans Mono\";color:#f00','',B+'<span class=k style=\"display:inline-block;transform:rotate(90deg)\"></span>'+B),'<svg "
    "width=40 height=20 style=\"position:absolute;left:28px;top:38px;transform:rotate(90deg)\"><rect width=20 height=20 fil"
    "l=red /><rect x=20 width=20 height=10 fill=blue /></svg>',b('rotate(90deg)','','<i class=k style=\"position:absolute;z"
    "-index:-1;left:-20px\"></i><i class=k style=\"position:absolute;left:30px\"></i>'),b('translate(10px,5px) scale(1)'),b"
    "('translate(10px,5px)','','<i class=k style=\"transform:scaleY(2);transform-origin:0 0\"></i>'),b('rotate(90deg)','out"
    "line:4px solid #f0f'),b('rotate(270deg) scale(1.25)','',B),n('rotate:90deg;scale:1.5;left:30px;top:30px;width:30px;hei"
    "ght:20px;background:#0f0','border-top:6px solid #f00','')];C.forEach(function(s,i){document.write('<div class=c style="
    "\"left:'+(i%12*100)+'px;top:'+(i/12|0)*100+'px\">'+s+'</div>')});document.querySelectorAll('.b')[22].scrollTop=8;var P"
    "=[[255,0,0,'r'],[0,0,255,'b'],[255,255,0,'y'],[0,255,0,'g'],[255,0,255,'m'],[0,255,255,'c'],[0,0,0,'k'],[255,255,255,'"
    ".'],[255,128,128,'R'],[128,128,255,'B'],[255,255,128,'Y'],[128,255,128,'G']];var M='0000000000000000020000400000000000"
    "000000000000000000000000000000,0000000000000000000018000000000000000000100000000000000000000000,0000000000000000000000"
    "000020000000000030000000000000000000000000,0000000000000000000000000020000000000030000000000000000000000000,0000000000"
    "000000030005800ac0016000300030006000400000000000000000,00000000000000000000000018200c900218060000000000000000000000000"
    "0,0000000000000000000000000000000030000000000000000000000000000000,000000000000000000000000080000000000000000000000000"
    "0000000000000,000000000000000000000000000000800060013002dc018600a4003c00080000,000000000000000000001c00048000800000000"
    "0100000000000000000000000,0000000000000000020000400000000000000000000000000000000000000000,000000000000000002000040000"
    "0000000000000000000000000000000000000,0000000000000000000005000280044000300030006000000000000000000000,000000000000000"
    "0000000000400000000000400000000000000000000000000,,,,0000000000000000038000000000000000000000000000000000000000000000,"
    "0000000000000000000000000000000000000200000000000000000000000000,00000000000000000000060003e000a0002003600400000000000"
    "00000000000,0000000000000000020000400000000000000000000000000000000000000000,00000000000000000000100000000000000018000"
    "00000000000000000000000,0000000000000000020000400000000000000000000000000000000000000000,00000000000000000200004000000"
    "00000000000000000000000000000000000,0000000000000000000000000020000000000030000000000000000000000000,00000000000015001"
    "a000d00064003c001800000000000000000000000000000,0000000000000000000000500050005000000000000000000000000000000000,,0000"
    "000000000000020000400000000000000000000000000000000000000000,000000000000000000000000000001000000000002000000000000000"
    "0000000,0000000000000000000000000000010000000000020000000000000000000000,000000000000000002000040000000000000000000000"
    "0000000000000000000,00000000000003e00000000000000000000000000000022003e0000000000000,000000000000006000200020002000200"
    "0200020002000000000000000000000'.split(',');requestAnimationFrame(function(){setTimeout(function(){C.forEach(function("
    "s,i){var o='';for(var y=3;y<96;y+=6){for(var x=3;x<96;x+=6){var v=paintedFramePixel(i%12*100+x,(i/12|0)*100+y),p=[0,2,"
    "4].map(function(k){return parseInt(v.substr(k,2),16)}),h='~';if(!(parseInt(M[i].charAt((y-3)/6*4+(x-3)/24|0)||0,16)>>("
    "3-(x-3)/6%4)&1))P.forEach(function(q){if(Math.abs(p[0]-q[0])<20&&Math.abs(p[1]-q[1])<20&&Math.abs(p[2]-q[2])<20)h=q[3]"
    "});o+=h}o+='/'}fetch('/api/tfp/'+i+'?v='+o)})},0)});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
