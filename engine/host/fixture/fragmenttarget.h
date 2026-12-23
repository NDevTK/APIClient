/* The fragment document (core/frame/fragment_scroll.h): HTML §7.4.6.4 "Scrolling to a fragment" after each navigation to a
   fragment. An entry is the element `:target` matches, the scroll position, the focused element and the `z-index` a `:target`
   rule gives, as Chrome 159.0.8154.112 has them for this page's own bytes.
   - `navigate`: each fragment, by id, by name, percent-encoded, empty, `top`, of nothing, and of an element in a closed details.
   - `history`: pushState(), replaceState(), a click on a link, and at and after `popstate` the traversals back over them, whose
     entries leave the scroll position out. A traversal comes before them: Chrome scrolls to the fragment on a document's first.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FRAGMENTTARGET_H
#define ENGINE_HOST_FIXTURE_FRAGMENTTARGET_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAGMENTTARGET[] =
    "<!doctype html><html><head><style>body{margin:0}div{height:1000px}p{margin:0;height:40px}:target{z-index:5}.in:has(:target)"
    "{z-index:6}</style></head><body><div id=s></div><p id=a></p><div></div><p id=b tabindex=0></p><div class=in><a name=n></a></div>"
    "<p id='&eacute;'></p><details id=d><summary></summary><p id=e></p></details><p id=h hidden></p><p id=x></p><p id=x tabindex=0></p>"
    "<a id=l href='#a'></a><div></div><script>"
    "var D=document,t=[];function R(k){var g=D.querySelector(':target'),f=D.activeElement;t.push((g?g.id||g.name||'?':'-')+'_'+"
    "(k?'':Math.round(scrollY)+'_')+(f===D.body?'-':f.id)+'_'+getComputedStyle(D.getElementById('a')).zIndex+"
    "(D.getElementById('d').open?'o':''))}function B(){return new Promise(function(r){addEventListener('popstate',function(){R(1);"
    "setTimeout(function(){R(1);r()},0)},{once:true});history.back()})}location.hash='z';R();"
    "['a','b','n','','a','top','%C3%A9','\\u00e9','missing','e','h','x','TOP','A','b','a b'].forEach(function(f){location.hash=f;R()});"
    "fetch('/api/fragt/navigate?v='+encodeURIComponent(t.join('.')));addEventListener('load',function(){setTimeout(async function(){"
    "history.pushState(null,'','?q');await B();t=[];location.hash='s';R();"
    "history.pushState(null,'','#a');R();history.replaceState(null,'','#b');R();D.getElementById('l').click();R();"
    "D.getElementById('a').remove();t.push(D.querySelectorAll(':target').length);D.body.prepend(D.getElementById('b'));"
    "location.hash='b';t.push(D.querySelector(':target').id);D.getElementById('b').id='c';t.push(D.querySelector(':target')?1:0);"
    "D.querySelector('#c').id='b';D.getElementById('s').insertAdjacentHTML('afterend','<p id=a>');await B();await B();await B();"
    "fetch('/api/fragt/history?v='+encodeURIComponent(t.join('.')))},0)});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
