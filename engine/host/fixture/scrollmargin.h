/* css-scroll-snap-1 §5.1's `scroll-margin` and §4.2's `scroll-padding`: their grammar, computed values and flow-relative
   names, and where scrollIntoView, focus and a fragment leave a scroll container and the viewport that have them. Chrome
   159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCROLLMARGIN_H
#define ENGINE_HOST_FIXTURE_SCROLLMARGIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCROLLMARGIN[] =
    "<!doctype html><html><head><style>html{scroll-padding:30px 0 10% 5px}body{margin:0}.s{width:200px;height:100px;overflo"
    "w:hidden;position:relative}.f{width:900px;height:900px;position:relative}.t{position:absolute;left:300px;top:400px;wid"
    "th:50px;height:20px}#w{position:absolute;top:3000px;left:0;width:20px;height:20px;scroll-margin-top:12px}#tall{height:"
    "6000px}#p{font-size:10px;scroll-margin:1em 2px;scroll-padding:1em 5%}</style></head><body><div id=p></div><div class=s"
    " id=s><div class=f><div class=t id=t></div></div></div><div id=tall></div><div id=w></div>"
    "<script>"
    "var N=0,q=function(k,v){fetch('/api/smg/'+k+'?v='+encodeURIComponent(v))};var K=['top','right','bottom','left'],L=['bl"
    "ock-start','block-end','inline-start','inline-end'];[['scroll-margin','1px'],['scroll-margin','1px 2em'],['scroll-marg"
    "in','1px 2px 3px'],['scroll-margin','-1px 2px 3px 4px'],['scroll-margin','calc(1px + 1em) 0'],['scroll-margin','5%'],["
    "'scroll-margin','auto'],['scroll-margin','2'],['scroll-margin','calc(1px + 1%)'],['scroll-margin-top','7vw'],['scroll-"
    "margin-top','1px 2px'],['scroll-margin-block','1px 2px'],['scroll-margin-block','3px'],['scroll-margin-inline','1px 1p"
    "x'],['scroll-margin-inline','1px auto'],['scroll-padding','auto'],['scroll-padding','1px auto 5%'],['scroll-padding','"
    "-1px'],['scroll-padding','calc(1px - 9px)'],['scroll-padding','calc(1px + 1%) 3px'],['scroll-padding-left','AUTO'],['s"
    "croll-padding-left','10% '],['scroll-padding-inline','auto 4px'],['scroll-padding-block','0'],['scroll-padding','inher"
    "it'],['scroll-padding','var(--none,4px) 1px'],['scroll-margin','1px 2px 3px 4px 5px'],['scroll-padding','calc(1px + 2p"
    "x + 3px + 4px + 5px + 6px + 7px + 8px + 9px + 10px + 11px + 12px) auto']].forEach(function(r,i){var e=document.createE"
    "lement('div'),f=r[0].indexOf('margin')>0?'scroll-margin':'scroll-padding';e.style.fontSize='10px';e.style.setProperty("
    "r[0],r[1]);document.body.appendChild(e);var c=getComputedStyle(e);q('c'+i,e.style.cssText.replace('font-size: 10px;','"
    "').trim()+'|'+K.map(function(s){return c.getPropertyValue(f+'-'+s)}).join(' ')+'|'+c.getPropertyValue(r[0]));e.remove("
    ")});var c=getComputedStyle(p);q('sh',['scroll-margin','scroll-padding','scroll-margin-block','scroll-padding-inline','"
    "scroll-margin-inline'].map(function(n){return c.getPropertyValue(n)}).join('|'));q('lg',L.map(function(s){return c.get"
    "PropertyValue('scroll-margin-'+s)+','+c.getPropertyValue('scroll-padding-'+s)}).join('|'));p.style.direction='rtl';p.s"
    "tyle.scrollMarginInlineStart='9px';p.style.scrollPaddingInlineEnd='8px';q('rtl',c.scrollMarginRight+'|'+c.scrollMargin"
    "Left+'|'+c.scrollPaddingLeft+'|'+c.scrollPaddingRight);q('sup',[CSS.supports('scroll-margin','1px'),CSS.supports('scro"
    "ll-margin','1%'),CSS.supports('scroll-padding','1%'),CSS.supports('scroll-padding','-1%'),'scrollMarginTop' in p.style"
    ",'scrollPaddingInline' in p.style].join());var I=0;function go(sm,sp,o){t.style.scrollMargin=sm;s.style.scrollPadding="
    "sp;s.scrollTo(o.x||0,o.y||0);t.scrollIntoView({block:o.b||'start',inline:o.i||'start',container:'nearest',behavior:'in"
    "stant'});q('v'+I++,[s.scrollLeft,s.scrollTop].join())}go('','',{});go('10px 20px 30px 40px','',{});go('10px 20px 30px "
    "40px','',{b:'end',i:'end'});go('10px 20px 30px 40px','',{b:'center',i:'center'});go('10px 20px 30px 40px','',{b:'neare"
    "st',i:'nearest'});go('10px 20px 30px 40px','',{b:'nearest',i:'nearest',x:900,y:900});go('','10px 20px 30px 40px',{});g"
    "o('','10px 20px 30px 40px',{b:'end',i:'end'});go('','10px 20px 30px 40px',{b:'center',i:'center'});go('','10px 20px 30"
    "px 40px',{b:'nearest',i:'nearest'});go('','10px 20px 30px 40px',{b:'nearest',i:'nearest',x:900,y:900});go('','10% 25%'"
    ",{});go('','10% 25%',{b:'end',i:'end'});go('5px','6px',{});go('-5px','6px',{b:'end',i:'end'});go('','60px 0',{});go(''"
    ",'60px 0',{b:'end'});go('','60px 0',{b:'center'});go('','60px 0',{b:'nearest'});go('50px','',{b:'nearest',i:'nearest'}"
    ");go('-15px','',{});go('-15px','',{b:'center'});go('-15px','',{b:'end'});go('-15px','',{b:'nearest'});go('','90px 0 30"
    "px',{});go('','',{b:'nearest',i:'nearest',x:290,y:395});go('10px','',{b:'nearest',i:'nearest',x:290,y:395});go('','20p"
    "x',{b:'nearest',i:'nearest',x:290,y:395});t.style.scrollMargin='';s.style.scrollPadding='';w.scrollIntoView();q('w0',s"
    "crollX+','+Math.round(scrollY));w.scrollIntoView(false);q('w1',Math.round(scrollY-(3020+innerHeight*.1-innerHeight)));"
    "scrollTo(0,0);w.tabIndex=0;w.focus();q('w2',Math.round(scrollY>0));location.hash='#w';setTimeout(function(){q('w3',Mat"
    "h.round(scrollY));document.documentElement.style.scrollPadding='';document.body.style.scrollPadding='99px';w.scrollInt"
    "oView();q('w4',Math.round(scrollY))},200);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
