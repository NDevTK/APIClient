/* The document of interpolation (core/animation/css_interpolation.h, core/animation/css_component_interpolation.h): a pair of values
   of each property a quarter of the way, by a paused CSS animation. Shadows, filters, positions, sizes, radii, origins, basic
   shapes, SVG lengths and paints, and the pairs that flip at the midpoint. Chrome 159.0.8154.112's computed values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_INTERPOLATION_H
#define ENGINE_HOST_FIXTURE_INTERPOLATION_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INTERPOLATION[] =
    "<!doctype html><html><head><style>body{margin:0;width:300px;color:#0a0}div{width:100px;height:40px;animation:1s linear"
    " -.25s paused}</style></head><body>"
    "<script>"
    "var T=[['box-shadow','0 0 0 red','4px 8px 16px 2px blue'],['box-shadow','none','4px 8px 16px 2px blue'],['box-shadow',"
    "'1px 1px red','9px 9px blue,4px 4px 4px red'],['box-shadow','inset 0 0 red','4px 4px red'],['box-shadow','0 0 4px','8p"
    "x 0 4px #000'],['text-shadow','none','4px 8px 16px #00f'],['filter','none','blur(8px)'],['filter','blur(4px) opacity(1"
    ")','blur(8px) opacity(.2)'],['filter','grayscale(1)','grayscale(0) brightness(2)'],['filter','blur(4px)','sepia(1)'],["
    "'filter','hue-rotate(0)','hue-rotate(80deg)'],['filter','drop-shadow(0 0 0 red)','drop-shadow(4px 4px 8px blue)'],['ba"
    "ckdrop-filter','blur(0px)','blur(20px)'],['filter','saturate(180%) blur(4px)','none'],['background-position','0 0','10"
    "0px 40px'],['background-position','0% 0%','100% 40px'],['background-position','0 0,8px 8px','40px 40px'],['background-"
    "position','right 8px top 0','0 0'],['background-size','10px 20px','50px 60px'],['background-size','auto','50px'],['bac"
    "kground-size','10px auto','50px auto'],['background-size','cover','50px'],['border-radius','0','40px'],['border-radius"
    "','4px 8px','50%'],['border-top-left-radius','4px 8px','8px 24px'],['transform-origin','0 0','100% 40px'],['transform-"
    "origin','0 0 0','8px 8px 40px'],['perspective-origin','0 0','100% 100%'],['perspective','none','400px'],['perspective'"
    ",'100px','500px'],['clip-path','inset(0)','inset(40px 20px round 8px)'],['clip-path','inset(0 100% 0 0)','inset(0 0 0 "
    "0)'],['clip-path','circle(0% at 50% 50%)','circle(80% at 0 0)'],['clip-path','polygon(0 0,100% 0,100% 100%)','polygon("
    "0 0,80% 0,40% 40%)'],['clip-path','polygon(0 0,100% 0)','polygon(0 0,80% 0,40% 40%)'],['clip-path','none','inset(4px)'"
    "],['clip-path','ellipse(10px 20px)','ellipse(50px 60px)'],['background-image','linear-gradient(red,blue)','linear-grad"
    "ient(blue,red)'],['background-image','linear-gradient(0deg,red 0%,blue 100%)','linear-gradient(80deg,red 40%,blue 80%)"
    "'],['background-image','none','linear-gradient(red,blue)'],['stroke-dashoffset','100','20'],['stroke-dashoffset','100p"
    "x','0'],['stroke-dasharray','4 8','8 16'],['stroke-dasharray','4','8 16'],['stroke-dasharray','none','8'],['stroke-wid"
    "th','1','5'],['fill','red','blue'],['fill','none','blue'],['stroke','currentcolor','red'],['aspect-ratio','1/1','4/1']"
    ",['aspect-ratio','auto','4/1'],['font-variation-settings','\"wght\" 100','\"wght\" 500'],['font-stretch','100%','200%'"
    "],['font-style','oblique 0deg','oblique 40deg'],['column-count','1','5'],['column-count','auto','5'],['vertical-align'"
    ",'0px','40px'],['vertical-align','top','40px'],['grid-template-columns','1fr 40px','3fr 80px'],['grid-template-columns"
    "','1fr','3fr 80px'],['background-color','currentcolor','transparent'],['outline-color','red','blue'],['text-indent','0"
    "','40%'],['line-height','1','3'],['letter-spacing','normal','4px'],['word-spacing','0','8px'],['flex-basis','auto','40"
    "px'],['flex-basis','0%','40px'],['gap','normal','8px'],['row-gap','4px','8px'],['font-weight','400','800'],['font-weig"
    "ht','normal','bold'],['width','auto','40px'],['height','min(10px,1em)','50px'],['max-height','0','400px'],['max-height"
    "','none','400px'],['margin-left','calc(10px + 5%)','30px'],['inset','0','auto'],['z-index','auto','4'],['color','oklab"
    "(.6 .1 .1)','oklab(.2 .1 -.1)'],['background-color','rgb(100 0 0/0)','rgb(200 100 0)'],['mask-size','4px','8px'],['sto"
    "p-color','red','blue'],['tab-size','4','8'],['text-decoration-color','red','blue'],['text-decoration-thickness','auto'"
    ",'8px'],['text-decoration-thickness','4px','8px'],['text-underline-offset','4px','8px']],s=document.createElement('sty"
    "le'),U='/api/ipo/';s.textContent=T.map(function(t,i){return '@keyframes k'+i+'{from{'+t[0]+':'+t[1]+'}to{'+t[0]+':'+t["
    "2]+'}}#e'+i+'{animation-name:k'+i+'}'}).join('');document.head.appendChild(s);var E=T.map(function(t,i){var e=document"
    ".createElement('div');e.id='e'+i;document.body.appendChild(e);return e});E.forEach(function(e,i){fetch(U+i+'?v='+encod"
    "eURIComponent(T[i][0]+':'+getComputedStyle(e).getPropertyValue(T[i][0])))});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
