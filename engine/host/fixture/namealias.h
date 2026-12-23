/* The name alias document: the legacy names of css-cascade-5 §3.1 "Property Aliasing". Each value is Chrome 159.0.8154.112's for
   this page's own bytes.
   - `computed`, `text`: an alias declared in a rule over its property's initial value, computed and read back; `!` marks an
     alias that reads otherwise than its property.
   - `script`: the alias as an attribute of a style. - `supports`: CSS.supports() of each, and of a property Chrome does not ship.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_NAMEALIAS_H
#define ENGINE_HOST_FIXTURE_NAMEALIAS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_NAMEALIAS[] =
    "<!doctype html><html><head></head><body><script>var D=document,L=[[\"word-wrap\",\"break-word\",\"overflow-wrap\"],[\"-webkit-ali"
    "gn-items\",\"center\",\"align-items\"],[\"-webkit-align-self\",\"center\",\"align-self\"],[\"-webkit-align-content\",\"space-between\",\"a"
    "lign-content\"],[\"-webkit-justify-content\",\"center\",\"justify-content\"],[\"-webkit-flex\",\"2 3 7px\",\"flex\"],[\"-webkit-flex-dir"
    "ection\",\"column\",\"flex-direction\"],[\"-webkit-flex-flow\",\"column wrap\",\"flex-flow\"],[\"-webkit-flex-grow\",\"2\",\"flex-grow\"],["
    "\"-webkit-flex-wrap\",\"wrap\",\"flex-wrap\"],[\"-webkit-order\",\"3\",\"order\"],[\"-webkit-border-radius\",\"3px\",\"border-radius\"],[\"-w"
    "ebkit-border-top-left-radius\",\"4px\",\"border-top-left-radius\"],[\"-webkit-box-sizing\",\"border-box\",\"box-sizing\"],[\"-webkit-b"
    "ox-shadow\",\"1px 2px 3px red\",\"box-shadow\"],[\"-webkit-margin-start\",\"3px\",\"margin-inline-start\"],[\"-webkit-margin-before\",\""
    "4px\",\"margin-block-start\"],[\"-webkit-padding-start\",\"0\",\"padding-inline-start\"],[\"-webkit-padding-after\",\"6px\",\"padding-bl"
    "ock-end\"],[\"-webkit-opacity\",\".5\",\"opacity\"],[\"-webkit-logical-width\",\"50px\",\"inline-size\"],[\"-webkit-max-logical-height\","
    "\"40px\",\"max-block-size\"],[\"-webkit-column-count\",\"2\",\"column-count\"],[\"-webkit-column-gap\",\"9px\",\"column-gap\"],[\"-webkit-c"
    "olumns\",\"3 20px\",\"columns\"],[\"-webkit-background-size\",\"10px 20px\",\"background-size\"],[\"-webkit-background-clip\",\"padding-"
    "box\",\"background-clip\"],[\"-webkit-font-feature-settings\",\"\\\"liga\\\" 0\",\"font-feature-settings\"],[\"-webkit-transform\",\"scale"
    "(2)\",\"transform\"],[\"-webkit-transform-origin\",\"1px 2px\",\"transform-origin\"],[\"-webkit-perspective\",\"30px\",\"perspective\"],["
    "\"-webkit-transition\",\"opacity 2s\",\"transition\"],[\"-webkit-animation-duration\",\"3s\",\"animation-duration\"],[\"-webkit-appeara"
    "nce\",\"none\",\"appearance\"],[\"grid-gap\",\"1px 2px\",\"gap\"],[\"grid-row-gap\",\"5px\",\"row-gap\"],[\"-webkit-user-select\",\"all\",\"user"
    "-select\"],[\"-webkit-text-size-adjust\",\"none\",\"text-size-adjust\"]],s=D.createElement('style'),G=function(k,v){fetch('/api/n"
    "al/'+k+'?v='+encodeURIComponent(v))},E=function(c){var e=D.createElement('p');e.className=c;D.body.appendChild(e);return e"
    "},M=function(n){return n.replace(/-([a-z])/g,function(m,c){return c.toUpperCase()}).replace(/^Webkit/,'webkit')};s.textCon"
    "tent=L.map(function(r,i){return'.k'+i+'{'+r[2]+':initial;'+r[0]+':'+r[1]+'}'}).join('');D.head.appendChild(s);G('computed'"
    ",L.map(function(r,i){var c=getComputedStyle(E('k'+i));return c.getPropertyValue(r[2])+(c.getPropertyValue(r[0])==c.getProp"
    "ertyValue(r[2])?'':'!')}).join('|'));G('text',L.map(function(r,i){return s.sheet.cssRules[i].style.cssText}).join('|'));G("
    "'script',L.map(function(r){var e=E(''),o=M(r[0])in e.style;e.style[M(r[0])]=r[1];return o+e.style.cssText}).join('|'));G('"
    "supports',L.map(function(r){return+CSS.supports(r[0],r[1])}).join('')+CSS.supports('hanging-punctuation','first'));</scrip"
    "t>"
    TF_CANVAS_INK
    "</body></html>";

#endif
