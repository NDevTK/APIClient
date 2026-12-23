/* css-images-3 §4.6 "Positioning Objects: the object-position property": the `<position>` it takes, its specified and
   computed values (g rows), and where an 80x40 canvas of four stripes is painted in a 60x60 box, read from the page's own
   last frame 10px apart (p rows: a letter per stripe, `.` the box's background). Chrome 159.0.8154.112's values and
   screenshot.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_OBJECTPOSITION_H
#define ENGINE_HOST_FIXTURE_OBJECTPOSITION_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_OBJECTPOSITION[] =
    "<!doctype html><html><head><style>body{margin:0}img,canvas{position:absolute;width:60px;height:60px;background:#000}</"
    "style></head><body><div id=d></div>"
    "<script>"
    "var Q=function(k,v){fetch('/api/opos/'+k+'?v='+encodeURIComponent(v))};['left','right 10px bottom 20%','top','bottom r"
    "ight','0','10px','25% 75%','calc(10px + 5%) top','left 10px top','top left 5px','1px 2px 3px','auto','10px left','cent"
    "er','right -5px top 2em','inherit','var(--n,left top)','RIGHT TOP'].forEach(function(v,i){d.style.objectPosition='';d."
    "style.objectPosition=v;Q('g'+i,CSS.supports('object-position',v)+'|'+d.style.objectPosition+'|'+getComputedStyle(d).ob"
    "jectPosition)});var P=[['fill','left top'],['contain','left top'],['contain','center bottom'],['cover','left'],['cover"
    "','right'],['none','10px 20px'],['none','right 5px bottom 5px'],['cover','20% 0'],['none','calc(100% + 5px) 10%'],['co"
    "ntain','50% 25%']],id=new ImageData(80,40),C=[[255,0,0],[255,0,255],[0,0,255],[255,255,0]];for(var i=0;i<3200;i++){var"
    " c=C[(i%80)/20|0];id.data.set([c[0],c[1],c[2],255],i*4)}P.forEach(function(p,i){var c=document.createElement('canvas')"
    ";c.width=80;c.height=40;c.style.cssText='object-fit:'+p[0]+';object-position:'+p[1]+';left:'+(10+70*(i%5))+'px;top:'+("
    "10+70*(i/5|0))+'px';document.body.appendChild(c);c.getContext('2d').putImageData(id,0,0)});requestAnimationFrame(funct"
    "ion(){setTimeout(function(){P.forEach(function(p,i){var r=[];for(var y=5;y<60;y+=10)for(var x=5;x<60;x+=10)r.push({ff0"
    "000:'r',ff00ff:'m','0000ff':'b',ffff00:'y','000000':'.'}[paintedFramePixel(10+70*(i%5)+x,10+70*(i/5|0)+y).replace(/^#/"
    ",'').slice(0,6)]||'?');Q('p'+i,r.join(''))})},0)});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
