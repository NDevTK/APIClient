/* The user agent's list rules document: HTML §15.3.7 Lists' margins and bullets of a list by the lists it is in, each pair and
   each triple of the five list elements; its `type` attribute rules; and §15.3.8 Tables' `table > tr`. Each value is
   Chrome 159.0.8154.112's for this page's own bytes.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LISTUA_H
#define ENGINE_HOST_FIXTURE_LISTUA_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LISTUA[] =
    "<!doctype html><html><body style='font-size:16px'>"
    "<script>"
    "var T=['dir','dl','menu','ol','ul'];"
    "function G(ch,f){var e=document.body,first;ch.forEach(function(t){var c=document.createElement(t);e.appendChild(c);"
    "first=first||c;e=c});var r=f(getComputedStyle(e));first.remove();return r}"
    "function M(s){return parseInt(s.marginTop)+(s.marginBottom===s.marginTop?'':'/'+s.marginBottom)+s.listStyleType[0]+"
    "parseInt(s.paddingLeft)}"
    "fetch('/api/lua/one?v='+T.map(function(a){return G([a],M)}).join('.'));"
    "fetch('/api/lua/two?v='+T.map(function(a){return T.map(function(b){return G([a,b],M)}).join('.')}).join('_'));"
    "fetch('/api/lua/three?v='+T.map(function(a){return T.map(function(b){return T.map(function(c){"
    "return G([a,b,c],function(s){return parseInt(s.marginTop)+s.listStyleType[0]})}).join('.')}).join('-')}).join('_'));"
    "fetch('/api/lua/type?v='+['ol','ul','li'].map(function(t){return ['1','a','A','i','I','NONE','Disc','circle','SQUARE','foo','']"
    ".map(function(v){var e=document.createElement(t);e.setAttribute('type',v);document.body.appendChild(e);"
    "var r=getComputedStyle(e).listStyleType;e.remove();return r}).join('.')}).join('_'));"
    "fetch('/api/lua/other?v='+[['ul','li'],['ol','li'],['dl','dd','ul'],['table','tr'],['table','tbody','tr']].map(function(c){"
    "return G(c,function(s){return s.display+'.'+s.listStyleType+'.'+s.verticalAlign+'.'+s.marginLeft+'.'+s.textAlign})}).join('_'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
