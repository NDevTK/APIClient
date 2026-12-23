/* The adopted style sheets document (core/idl_observable_array.h, core/css/style_sheet_list.h, css_style_sheet.h):
   `adoptedStyleSheets` of a document and of shadow trees. Each value is Chrome 159.0.8154.112's for this page's own bytes.
   - `cascade`: the `z-index` the adopted sheets give, by their order among a tree's sheets, twice in one list, shared by
     three trees, and after each way a page changes a sheet or the list.
   - `array`: the observable array under the array methods and the operations its proxy traps.
   - `errors`: what the list refuses, and what it holds after a refusal.
   - `replace`: `replace()` and `replaceSync()` on a constructed sheet and on another.
   - `adopt`: the list of a shadow root whose host moves to another document.
   `adoptedfork` is the same list in the worlds of a fork.
   Two of test_forced.c's exploring documents (its TF_DOCS table). Each ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ADOPTEDSHEETS_H
#define ENGINE_HOST_FIXTURE_ADOPTEDSHEETS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ADOPTEDSHEETS[] =
    "<!doctype html><html><head><style id=st>p{z-index:1}@layer a{p{z-index:2}}</style></head><body><p id=p></p><div id=h1></div>"
    "<div id=h2></div><script>"
    "function Z(e){return getComputedStyle(e).zIndex}function $(i){return document.getElementById(i)}"
    "function C(t,o){var s=new CSSStyleSheet(o);s.replaceSync(t);return s}"
    "function R(e,h){var r=e.attachShadow({mode:'open'});r.innerHTML=h;return r}"
    "function T(f){try{var v=f();return v===undefined?'u':String(v)}catch(e){return e.name}}"
    "var D=document,p=$('p'),r1=R($('h1'),'<style>i{z-index:10}</style><i></i>'),r2=R($('h2'),'<i></i>'),"
    "i1=r1.querySelector('i'),i2=r2.querySelector('i'),s1=C('p,i{z-index:20}'),s2=C('p,i{z-index:21}:host{z-index:22}'),t=[];"
    "function A(){t.push(Z(p)+'_'+Z(i1)+'_'+Z(i2)+'_'+Z(r2.host))}A();"
    "[function(){D.adoptedStyleSheets=[s1]},function(){r1.adoptedStyleSheets=[s1,s2]},function(){r2.adoptedStyleSheets.push(s2,s1)},"
    "function(){r2.adoptedStyleSheets.push(s2)},function(){s2.insertRule('i{z-index:23}',2)},function(){s2.deleteRule(2)},"
    "function(){s2.disabled=true},function(){s2.disabled=false},function(){s2.replaceSync('i{z-index:24}')},function(){"
    "s2.media.mediaText='print'},function(){s2.media.mediaText=''},function(){s2.cssRules[0].style.zIndex=25},function(){"
    "r1.adoptedStyleSheets.reverse()},function(){r1.adoptedStyleSheets.length=0},function(){r2.adoptedStyleSheets.splice(0,2)},"
    "function(){D.adoptedStyleSheets=[C('@layer a{p{z-index:26}}')]},function(){D.adoptedStyleSheets[0]=C('p{z-index:27}',{media:"
    "'print'})},function(){D.adoptedStyleSheets.pop()},function(){D.adoptedStyleSheets=[C('p{z-index:28}')];var x=D.createElement("
    "'style');x.id='x';x.textContent='p{z-index:29}';D.head.append(x)},function(){$('x').remove()}]"
    ".forEach(function(f){f();A()});fetch('/api/adopt/cascade?v='+t.join('.'));"
    "D.adoptedStyleSheets=[];var a=D.adoptedStyleSheets,n=function(){return a.map(function(s){return s===s1?1:s===s2?2:0}).join('')};"
    "t=[Array.isArray(a),a===D.adoptedStyleSheets,a.push(s1,s2),n(),D.styleSheets.length,a.length,a.indexOf(s2),a.includes(s1),"
    "Object.keys(a),1 in a,2 in a,'length' in a,'push' in a,T(function(){return delete a[0]}),T(function(){return delete a[1]}),n(),"
    "T(function(){'use strict';delete a[5]}),T(function(){a[3]=s1}),n(),T(function(){'use strict';a[3]=s1}),T(function(){a[1]=s2}),n(),"
    "T(function(){a.length=9}),T(function(){'use strict';a.length=9}),T(function(){a.length=1.5}),T(function(){a.length='1'}),n(),"
    "T(function(){a.length={valueOf:function(){return 0}}}),n(),T(function(){a.unshift(s2,s1)}),n(),T(function(){Object.freeze(a)}),"
    "Reflect.preventExtensions(a),Object.isExtensible(a),T(function(){a.foo=5;return a.foo}),Object.keys(a),delete a.foo,"
    "JSON.stringify(Object.getOwnPropertyDescriptor(a,'length')),JSON.stringify(Object.getOwnPropertyDescriptor(a,'0')),"
    "Object.getOwnPropertyDescriptor(a,'7'),Object.getOwnPropertyNames(a),Reflect.defineProperty(a,'0',{get:function(){}}),"
    "Reflect.defineProperty(a,'0',{value:s1,writable:false}),Reflect.defineProperty(a,'0',{value:s1}),n(),"
    "Reflect.defineProperty(a,'length',{value:0,enumerable:true}),T(function(){return Reflect.defineProperty(a,'length',{writable:true})}),T(function(){return Reflect.defineProperty(a,'0',{writable:true})}),"
    "Reflect.defineProperty(a,'length',{value:1}),n(),Object.prototype.toString.call(a),a.constructor===Array,[].concat(a).length,"
    "[...a].length,T(function(){D.adoptedStyleSheets=a}),n(),T(function(){D.adoptedStyleSheets=new Set([s2,s1,s2])}),n(),a.lastIndexOf(s2),"
    "a.slice(1).length,Array.isArray(a.slice(1)),T(function(){a.sort();return n()}),T(function(){a.fill(s1,1);return n()}),"
    "Object.getOwnPropertyDescriptor(Document.prototype,'adoptedStyleSheets').set.name,'adoptedStyleSheets' in ShadowRoot.prototype];"
    "fetch('/api/adopt/array?v='+encodeURIComponent(t.join('|')));"
    "var f=D.createElement('iframe');D.body.append(f);var W=f.contentWindow,o=new W.CSSStyleSheet();a.length=0;"
    "t=[T(function(){D.adoptedStyleSheets=[s1,$('st').sheet]}),n(),T(function(){a.push(s2,{})}),n(),T(function(){a.push(o)}),n(),"
    "T(function(){D.adoptedStyleSheets=[s1,{}]}),n(),T(function(){D.adoptedStyleSheets=s1}),T(function(){D.adoptedStyleSheets=null}),"
    "T(function(){a[0]=null}),n(),T(function(){W.document.adoptedStyleSheets=[s1]}),T(function(){W.document.adoptedStyleSheets=[o]}),"
    "W.document.adoptedStyleSheets.length,T(function(){a.length=-1}),T(function(){a.length=NaN}),n(),T(function(){"
    "a[0]=$('st').sheet}),n(),T(function(){D.styleSheets[0].replaceSync('')}),T(function(){return Object.getOwnPropertyDescriptor("
    "Document.prototype,'adoptedStyleSheets').get.call({})})];fetch('/api/adopt/errors?v='+encodeURIComponent(t.join('|')));"
    "var m=C('i{z-index:40}'),h=D.createElement('div');D.body.append(h);var r3=R(h,'<i></i>');r3.adoptedStyleSheets=[m];"
    "t=[Z(r3.firstChild)];W.document.body.append(h);t.push(r3.adoptedStyleSheets.length,W.getComputedStyle(r3.firstChild).zIndex);"
    "D.body.append(h);t.push(r3.adoptedStyleSheets.length,Z(r3.firstChild),T(function(){r3.adoptedStyleSheets=[m]}),Z(r3.firstChild));"
    "h.remove();t.push(r3.adoptedStyleSheets.length);D.body.append(h);t.push(Z(r3.firstChild));"
    "fetch('/api/adopt/adopt?v='+t.join('.'));"
    "var q=C('p{z-index:30}');D.adoptedStyleSheets=[q];t=[Z(p)];var k=q.replace('@import \"x.css\";p{z-index:31}b{}');"
    "t.push(k instanceof Promise,q.cssRules.length,Z(p),T(function(){q.replaceSync('p{z-index:32}')}),T(function(){q.insertRule('b{}')}),"
    "Z(p));k.then(function(v){t.push(v===q,q.cssRules.length,Z(p));return $('st').sheet.replace('p{}')}).catch(function(e){"
    "t.push(e.name);return CSSStyleSheet.prototype.replace.call({},'')}).catch(function(e){t.push(e.name);return q.replace()})"
    ".catch(function(e){t.push(e.name,q.replace.length);return q.replace({toString:function(){throw new RangeError}})})"
    ".catch(function(e){t.push(e.name);fetch('/api/adopt/replace?v='+t.join('.'))});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* Two arms that each write what the page's first adopted list holds, one the list and one its sheet, and a third that writes
   neither: `/api/adfork<arm>` is the `z-index` and the list's length in the arm, a task later. */
static const char HTML_ADOPTEDFORK[] =
    "<!doctype html><html><body><p id=p></p><script>var s=new CSSStyleSheet(),z=new CSSStyleSheet(),k=0;"
    "s.replaceSync('p{z-index:1}');z.replaceSync('p{z-index:2}');document.adoptedStyleSheets=[s];"
    "if(location.hash==='#list'){document.adoptedStyleSheets.push(z);k=1}"
    "else if(location.hash==='#sheet'){s.replaceSync('p{z-index:3}');k=2}"
    "setTimeout(function(){fetch('/api/adfork'+k+'?v='+getComputedStyle(document.getElementById('p')).zIndex+'.'+"
    "document.adoptedStyleSheets.length)},0);</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
