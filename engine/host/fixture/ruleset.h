/* The rule set document (core/css/rule_set.h): elements whose rules are filed under each kind of key, and the `z-index` the
   last matching one gives. Each value is Chrome 159.0.8154.112's for this page's own bytes.
   - `keys`: an id, classes, an attribute, a type in either case, the states, the lists of one and of more.
   - `ancestors`: what an ancestor's names decide, by child, descendant and sibling combinators, and in a shadow tree.
   - `specificity`: for pairs of selectors of one element, whether the first outweighs the later one (Selectors 4 §16).
   - `edits`: one element after each way CSSOM changes the rules of a sheet, a grouping rule and a media list.
   - `quirks`: a class and an id of another case, in this no-quirks document and in a quirks one.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_RULESET_H
#define ENGINE_HOST_FIXTURE_RULESET_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_RULESET[] =
    "<!doctype html><html><style>*{z-index:1}SPAN{z-index:2}.a{z-index:3}.aB{z-index:4}#i{z-index:5}#I{z-index:6}"
    "[data-x]{z-index:7}b[title='q']{z-index:8}a:link{z-index:9}:root{z-index:10}.p.q,.r u,i{z-index:11}:is(.s){z-index:12}"
    ":is(em,.t){z-index:13}input:focus{z-index:14}.u:not(.v){z-index:15}.w::before,.w{z-index:16}.w::before{content:'';z-index:17}"
    ":where(.s) .s2{z-index:18}.x>.y .z{z-index:19}.k~.l>.m{z-index:20}.no .z{z-index:99}.k .m{z-index:98}[lang] h6{z-index:21}"
    "#o h5{z-index:22}main h5{z-index:23}.c1{& .d{z-index:24}&.d{z-index:25}.e &{z-index:26}}@scope(.f){.g{z-index:27}:scope{"
    "z-index:28}}.h,.h2,.h3{z-index:29}.h3{z-index:30}</style><body>"
    "<div id=k><span></span><span class=a></span><span class=ab></span><span class='x aB a'></span><p id=i></p><p id=I></p>"
    "<p data-x=1></p><b title=q></b><b></b><a href=/></a><a></a><p class='q p'></p><p class=p></p><i></i><u></u><p class=s></p>"
    "<em></em><p class=t></p><input><p class=u></p><p class='u v'></p><p class=w></p><p class='h h3 h2'></p><p class='a a'></p>"
    "<svg><foreignObject class=a></foreignObject></svg></div>"
    "<div id=n><div class=s><p class=s2></p></div><div class=x><div class=y><p><q class=z></q></p></div><p class=z></p></div>"
    "<div class=k></div><div class=l><p class=m></p><p><q class=m></q></p></div><p lang=en><tt></tt></p><div lang=en><h6></h6></div>"
    "<h6></h6><div id=o><main><h5></h5></main></div><main><h5></h5></main><div class='c1 d'><p class=d></p></div><div class=e>"
    "<p class=c1></p></div><div class=f><p class=g></p></div><p class=g></p><div id=host class=z></div></div><script>"
    "function Z(e,p){return getComputedStyle(e,p).zIndex}var host=document.getElementById('host');"
    "host.attachShadow({mode:'open'}).innerHTML='<style>.y .z{z-index:40}.z{z-index:41}p{z-index:42}div p.w{z-index:43}"
    "</style><i class=z></i><div class=y><i class=z></i><p></p><p class=w></p></div>';"
    "document.querySelector('input').focus();"
    "fetch('/api/rset/keys?v='+[].map.call(document.querySelectorAll('html,#k *'),function(e){return Z(e)}).join('.')+'.'+"
    "Z(document.querySelector('.w'),'::before'));"
    "fetch('/api/rset/ancestors?v='+[].map.call(document.querySelectorAll('#n *'),function(e){return Z(e)}).join('.')+'_'+"
    "[].map.call(host.shadowRoot.querySelectorAll('*'),function(e){return Z(e)}).join('.'));"
    "var e=document.createElement('style');e.textContent='@media all{#n .m{z-index:50}#n .m{z-index:51}}';document.head.append(e);"
    "var m=document.querySelector('#n .l .m'),t=[Z(m)],w=e.sheet,g=w.cssRules[0];[function(){g.deleteRule(1)},function(){"
    "g.insertRule('#n .m{z-index:52}',1)},function(){g.media.mediaText='print'},function(){g.media.appendMedium('all')},function(){"
    "g.media.deleteMedium('all')},function(){w.insertRule('#n .m{z-index:53}',0)},function(){w.cssRules[0].selectorText='.o'},"
    "function(){w.cssRules[0].selectorText='#n .l>.m'},function(){w.cssRules[0].style.zIndex=54},function(){w.media.appendMedium('print')},"
    "function(){w.media.deleteMedium('print')},function(){w.disabled=true},function(){w.disabled=false},function(){w.deleteRule(0)},"
    "function(){e.textContent='#n .m{z-index:55}'},function(){e.remove()}].forEach(function(f){f();t.push(Z(m))});"
    "fetch('/api/rset/edits?v='+t.join('.'));"
    "var x=document.createElement('div');x.className='g h';x.innerHTML='<p class=\"a b\" id=x title=t></p>';document.body.append(x);"
    "e=document.createElement('style');document.head.append(e);t=[];['p:first-child|p',':first-child|p',':is(.a.b)|p.a',"
    "':is(.a.b)|.a[title]',':not(.c.d)|p.a',':is(div p)|p',':is(.g p,p)|div p',':is(#x,q)|.a.b.a',':where(#x)|p',"
    "':where(:is(#x),:not(.c))|p',':nth-child(1 of .a.b)|.a.b',':nth-child(1 of .a.b)|.a.b.a.b',':nth-child(1)|p',"
    "'p:not(:is(.c .d.e))|.a.b.a',':not(:not(.a.b))|p.a','div:has(.a.b) p|.g .a',':is(.g .a.b,#y)|.g.h .a.b',"
    "'.g.h{.a{z-index:7!important}}|.g .a','.g.h,#y{.a{z-index:7!important}}|.g.g.h.h .a.b','.g .a{&.b{z-index:7!important}}|.a.b.a'].forEach(function(s){"
    "s=s.split('|');e.textContent=(s[0].indexOf('{')<0?s[0]+'{z-index:7!important}':s[0])+s[1]+'{z-index:8!important}';t.push(Z(x.firstChild)==7?1:0)});"
    "e.remove();fetch('/api/rset/specificity?v='+t.join('.'));"
    "var f=document.createElement('iframe');document.body.appendChild(f);var d=f.contentDocument;"
    "d.open();d.write('<style>.aB{z-index:4}#I{z-index:6}</style><p class=ab></p><p class=AB></p><p id=i></p><p id=I></p>');d.close();"
    "fetch('/api/rset/quirks?v='+d.compatMode+'.'+[].map.call(d.querySelectorAll('p'),function(e){return Z(e)}).join('.')+'.'+"
    "d.querySelectorAll('.Ab').length+'.'+document.querySelectorAll('#k .ab').length+'.'+document.querySelectorAll('#k #I').length);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
