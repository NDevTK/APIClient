/* The DOM document: Web IDL and DOM member semantics over what the page knows: the node algorithms, live collections, token
   lists, selectors and event dispatch. What it asks with an unknown is the domunknown document's (fixture/domunknown.h).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DOM_H
#define ENGINE_HOST_FIXTURE_DOM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DOM[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    /* THE REAL DOM, through document/Element/Node rather than a host-edge stand-in. Four things the tree
       components must get right and had no fixture for: interface members live on a PROTOTYPE (so two elements
       share one function object), `[LegacyNullToEmptyString] DOMString data` turns null into "" instead of the
       four characters `null`, `DOMString? textContent` set to null leaves NO child, and `nodeValue` is a NODE
       member that answers null on an element. */
    "var e1 = document.createElement('div'); var e2 = document.createElement('span');"
    "fetch('/api/protoid?v=' + (e1.getAttribute === e2.getAttribute ? 'shared' : 'percopy'));"
    "var tx = document.createTextNode('base'); e1.appendChild(tx); tx.data = null;"
    "fetch('/api/cdnull?v=' + (tx.data === '' ? 'empty' : 'wrong'));"
    "e1.textContent = null;"
    "fetch('/api/tcnull?v=' + (e1.childNodes.length === 0 ? 'nochild' : 'child'));"
    "fetch('/api/nodeval?v=' + (e1.nodeValue === null ? 'null' : 'wrong'));"
    "e1.textContent = 'tcSET'; fetch('/api/tcset?v=' + e1.textContent);"
    /* §4.4 THE NODE ALGORITHMS. Each is one spec sentence, and each answers with a token only the correct
       behaviour produces — every one of them was ABSENT, so a page doing any of this stopped there. */
    "fetch('/api/nodeconst?v=' + (document.body.nodeType === Node.ELEMENT_NODE ? 'isconst' : 'wrong'));"
    /* §4.4's baseURI IS THE DOCUMENT'S ADDRESS, so it is the address Location reports and not a different
       string. This fixture used to install the Document at "https://x.test" and Location at
       "https://x.test/p" — two answers to "where is this document", which no browser has and which only held
       because one caller passed each. One address now reaches both. */
    "fetch('/api/baseuri?v=' + (document.body.baseURI === 'https://x.test/p' ? 'base' : 'wrong'));"
    "var c1 = document.createElement('p'); c1.setAttribute('k','v'); var c2 = c1.cloneNode(true);"
    "fetch('/api/equalnode?v=' + (c1.isEqualNode(c2) && !c1.isSameNode(c2) ? 'iseq' : 'wrong'));"
    /* §4.4 cloneNode is a WALK and a COPY, and the oracles only ever compared a clone to its original with
       isEqualNode — which is itself a walk, so a matched pair of bugs in the two would agree with each other.
       These assert the copy's own properties instead: shallow takes no children, deep takes the whole subtree,
       attributes come with it, the copy is DETACHED and is not the original, and mutating the copy leaves the
       original alone. */
    "var cw = document.createElement('div'); cw.setAttribute('id', 'cwid');"
    "cw.innerHTML = '<p class=\"a\">x<b>y</b></p><i>z</i>';"
    "document.body.appendChild(cw);"
    "var csh = cw.cloneNode(); var cdp = cw.cloneNode(true);"
    "cdp.querySelector('b').setAttribute('k', 'v');"
    "fetch('/api/clone?sh=' + (csh.childNodes.length === 0 && csh.getAttribute('id') === 'cwid' ? 'shallow' : 'wrong')"
    " + '&dp=' + encodeURIComponent(cdp.innerHTML)"
    " + '&det=' + (cdp.parentNode === null && cdp !== cw && !cdp.isConnected ? 'detached' : 'wrong')"
    " + '&orig=' + (cw.querySelector('b').getAttribute('k') === null ? 'untouched' : 'shared'));"
    /* §4.10 a `<template>`'s children are on its CONTENT fragment, not under it, so a walk that follows
       first_child copies the template and none of its markup. Whatever this engine does, it should be stated by
       a test rather than discovered by a page. */
    "var ct = document.createElement('div');"
    "ct.innerHTML = '<template><b>tc</b></template>';"
    "var ctc = ct.cloneNode(true);"
    "fetch('/api/clonetpl?v=' + encodeURIComponent(ctc.innerHTML));"
    "fetch('/api/position?v=' + ((document.body.compareDocumentPosition(c1) & Node.DOCUMENT_POSITION_DISCONNECTED) ? 'isdisc' : 'wrong'));"
    /* The interface OBJECTS: `instanceof` up the whole chain, and a derived one inheriting Node's constants. */
    "fetch('/api/iface?v=' + (document.body instanceof Element && document.body instanceof Node &&"
    " document instanceof Document && tx instanceof Text && tx instanceof CharacterData &&"
    " Text.ELEMENT_NODE === 1 ? 'isiface' : 'wrong'));"
    /* §4.2.10.1/§4.2.10.2: childNodes and children are LIVE, which is the difference a static array cannot express
       — read the length, append, read it again. querySelectorAll is the one that is genuinely STATIC, and all
       three are real interfaces now rather than Arrays, so `.map` is honestly absent as the spec has it. */
    "var lv = document.createElement('div'); document.body.appendChild(lv);"
    "lv.appendChild(document.createElement('i')); lv.appendChild(document.createTextNode('t'));"
    "var lvc = lv.childNodes; var lve = lv.children; var lvq = lv.querySelectorAll('i');"
    "var lvn0 = lvc.length + ':' + lve.length + ':' + lvq.length;"
    "lv.appendChild(document.createElement('b'));"
    "var lvn1 = lvc.length + ':' + lve.length + ':' + lvq.length;"
    "fetch('/api/live?v=' + (lvn0 === '2:1:1' && lvn1 === '3:2:1'"
    " && lv.childNodes === lvc && lv.children === lve && lvq instanceof NodeList"
    " && lve instanceof HTMLCollection && lvc[0] === lv.firstChild && typeof lvc.map === 'undefined'"
    " ? 'islive' : 'wrong'));"
    /* §4.2.10.2 Interface HTMLCollection's NAMED getter — `getter Element? namedItem(DOMString name)`, whose
       method steps are "If key is the empty string, return null" and then the first element matching the
       supported property names. `children.foo` is how a great deal of older code reaches its own markup. */
    "var nb = document.createElement('u'); nb.setAttribute('id', 'namedkid'); lv.appendChild(nb);"
    "fetch('/api/named?v=' + (lv.children.namedItem('namedkid') === nb && lv.children.namedkid === nb"
    " && lv.children.nosuch === undefined ? 'isnamed' : 'wrong'));"
    /* §4.9 matches / closest, and §7.1's DOMTokenList — the two questions a router asks and the way a bundle
       gates a branch of its UI. classList holds NO tokens of its own: they are the `class` attribute split, so
       a write through the list and a write through setAttribute are the same write, and it time-travels
       because the attribute does. `classList === classList` is [SameObject] and a page relies on it. */
    "var cl = document.createElement('div'); cl.className = 'a b'; document.body.appendChild(cl);"
    "var cll = cl.classList;"
    "cll.add('c'); cll.add('a');"          /* already present: a set, so no duplicate */
    "cll.remove('b');"
    "var tg1 = cll.toggle('d'); var tg2 = cll.toggle('d');"        /* on, then off */
    "var tg3 = cll.toggle('a', true);"     /* force keeps it, and answers force */
    "var rp = cll.replace('c', 'e');"
    /* 'a b' +c +a(dup) -b +d -d a(force) c->e  ==>  'a e' */
    "fetch('/api/classlist?v=' + (cl.getAttribute('class') === 'a e'"
    " && tg1 === true && tg2 === false && tg3 === true && rp === true"
    " && cll.contains('e') && !cll.contains('b') && cll.length === 2 && cll.item(0) === 'a'"
    " && cl.classList === cll ? 'iscl' : 'wrong'));"
    /* §3.9's INDEXED PROPERTY GETTER — `list[0]` is a LOOKUP, not a property, which is the whole difference:
       it answers against the attribute as it is NOW, so it cannot go stale the way a written-out index would.
       And §3.7.9 Iterable declarations gives an interface with an INDEXED PROPERTY GETTER one
       %Array.prototype.values% as its @@iterator — that is its first arm, and §3.7.10 is the ASYNCHRONOUS
       declaration, which a DOMTokenList does not make — so `for..of` and
       spread over a classList are ordinary code that had nothing. */
    "var clj = [];"
    "for (var cq = 0; cq < cll.length; cq++) clj.push(cll[cq]);"
    "var clspread = [].concat.apply([], [[...cll]]);"
    "var clfor = ''; for (var ct of cll) clfor += ct;"
    "var clkeys = Object.keys(cll).join(',');"
    "cll.add('z');"   /* the lookup is live: index 2 exists only after this */
    "fetch('/api/clindex?v=' + (clj.join('') === 'ae' && clspread.join('') === 'ae' && clfor === 'ae'"
    " && clkeys === '0,1' && cll[2] === 'z' && cll[9] === undefined && !(5 in cll) && (1 in cll)"
    " ? 'isindex' : 'wrong'));"
    "cll.remove('z');"
    /* The list is a VIEW: a write through the attribute is visible through the list, with nothing to sync. */
    "cl.setAttribute('class', 'x y'); "
    "fetch('/api/clview?v=' + (cll.length === 2 && cll.contains('y') && String(cll) === 'x y'"
    " ? 'isview' : 'wrong'));"
    "var m1 = cl.matches('div.x'); var m2 = cl.matches('span');"
    "var inner = document.createElement('b'); cl.appendChild(inner);"
    "var c1 = inner.closest('div'); var c2 = inner.closest('nav');"
    "fetch('/api/matches?v=' + (m1 && !m2 && c1 === cl && c2 === null"
    " && inner.closest('b') === inner ? 'ismatch' : 'wrong'));"
    /* §4.9: a selector that does not parse is a SyntaxError, never a quiet `false`. */
    "var msy = 'wrong'; try { cl.matches('!!!'); } catch (e) { msy = 'issyn'; }"
    "fetch('/api/matchbad?v=' + msy);"
    /* §2.9 THE PROPAGATION PATH. One dispatch walks the target and then its ancestors: `target` stays put,
       `currentTarget` moves, and the phase goes AT_TARGET then BUBBLING_PHASE. The old delivery enqueued each
       listener as its own job with no walk between them, so none of this could be observed. */
    "var bpar = document.createElement('section'); var bkid = document.createElement('em');"
    "bpar.appendChild(bkid); document.body.appendChild(bpar); var btrace = '';"
    "bkid.addEventListener('bub', function(e){ btrace += 'K' + e.eventPhase + (e.target === bkid ? 't' : '?')"
    " + (e.currentTarget === bkid ? 'c' : '?'); });"
    "bpar.addEventListener('bub', function(e){ btrace += 'P' + e.eventPhase + (e.target === bkid ? 't' : '?')"
    " + (e.currentTarget === bpar ? 'c' : '?'); });"
    "bkid.dispatchEvent(new Event('bub', { bubbles: true }));"
    "fetch('/api/bubble?v=' + (btrace === 'K2tcP3tc' ? 'isbubble' : 'wrong'));"
    /* An event that does not bubble reaches the target alone, and stopPropagation ends the walk after it. */
    "btrace = ''; bkid.dispatchEvent(new Event('bub'));"
    "var nb = btrace;"
    "btrace = ''; bkid.addEventListener('stp', function(e){ btrace += 'K'; e.stopPropagation(); });"
    "bpar.addEventListener('stp', function(e){ btrace += 'P'; });"
    "bkid.dispatchEvent(new Event('stp', { bubbles: true }));"
    "fetch('/api/nobubble?v=' + (nb === 'K2tc' && btrace === 'K' ? 'isnobub' : 'wrong'));"
    /* §2.9's CAPTURING leg. A capturing listener on the ancestor runs BEFORE the target's, at eventPhase 1 —
       the walk goes down the path and then back up it, which is why the target is its own leg and not an end
       of one. A registration with no options is not capturing, so the two must interleave in that order. */
    "btrace = '';"
    "bpar.addEventListener('cap', function(e){ btrace += 'Pc' + e.eventPhase; }, true);"
    "bpar.addEventListener('cap', function(e){ btrace += 'Pb' + e.eventPhase; });"
    "bkid.addEventListener('cap', function(e){ btrace += 'K' + e.eventPhase; });"
    "bkid.dispatchEvent(new Event('cap', { bubbles: true }));"
    "fetch('/api/capture?v=' + (btrace === 'Pc1K2Pb3' ? 'iscap' : 'wrong'));"
    /* §2.7's dedup key is (type, callback, CAPTURE), so ONE function registered both ways is TWO listeners —
       and removing it with the wrong flag removes neither. */
    "var dupn = 0; var dupf = function(){ dupn++; };"
    "bpar.addEventListener('dup', dupf, true); bpar.addEventListener('dup', dupf);"
    "bpar.addEventListener('dup', dupf, true);"   /* the exact same registration: does nothing */
    "bpar.dispatchEvent(new Event('dup'));"
    "var dup1 = dupn; bpar.removeEventListener('dup', dupf); dupn = 0;"
    "bpar.dispatchEvent(new Event('dup'));"
    "fetch('/api/dedup?v=' + (dup1 === 2 && dupn === 1 ? 'isdedup' : 'wrong'));"
    /* §2.9 "inner invoke" step 2: `once` removes the listener BEFORE calling it, so a re-entrant dispatch from
       inside the handler cannot run it a second time — which is exactly what `once` exists to prevent, and it
       is also the only way to tell "removed before" from "removed after". */
    "var oncen = 0;"
    "bpar.addEventListener('one', function(){ oncen++; if (oncen < 5) bpar.dispatchEvent(new Event('one')); },"
    " { once: true });"
    "bpar.dispatchEvent(new Event('one'));"
    "bpar.dispatchEvent(new Event('one'));"
    "fetch('/api/once?v=' + (oncen === 1 ? 'isonce1' : 'wrong'));"
    /* …AND THE REGRESSION GUARD ON THE OTHER MEMBER OF THAT UNION SHAPE, which is the half this change could
       have broken rather than fixed. `addEventListener`'s third argument is `(AddEventListenerOptions or
       boolean)`, so an omitted or null one now runs the §3.2.17 walk where it used to get a hand-built
       `{capture: false}`. DOM §2.7 Interface EventTarget's flatten options is "If options is a boolean, then
       return options" over the CONVERTED value, so `capture` must still be false on both spellings: two
       non-capturing listeners on the ANCESTOR, dispatched from the child, run in registration order at
       BUBBLING_PHASE. A capturing one would run first and at phase 1, which `D3N3` refuses. */
    "var uacap = '';"
    "bpar.addEventListener('uadef', function(e){ uacap += 'D' + e.eventPhase; });"
    "bpar.addEventListener('uadef', function(e){ uacap += 'N' + e.eventPhase; }, null);"
    "bkid.dispatchEvent(new Event('uadef', { bubbles: true }));"
    "fetch('/api/aelcapdef?v=' + (uacap === 'D3N3' ? 'iscapdef' : 'cap' + uacap));"
    /* …AND `passive` MUST STILL BE UNSET, which is the half the walk could have filled in. DOM §2.7's flatten
       more options leaves it null when the member does not exist and add an event listener step 4 then fills
       it from the DEFAULT PASSIVE VALUE — true for a "wheel" listener on a Window, a Document, its document
       element or its body, and false anywhere else. Both sides are asked with the SAME registration spelling
       (options omitted) and differ only in the TARGET, so what the pair reads is the tristate itself: the
       body's listener is passive, so DOM §2.2's in passive listener flag is set around it and
       `preventDefault` does nothing; the `<section>`'s is not, so the same call cancels. A walk that placed
       `passive` as `false` instead of leaving it absent would read `U-cancel` here and would be the same
       IDL_BOOLEAN-folds-absence defect the popover rows above are about, arriving at a different member. */
    "var uawh = '';"
    "document.body.addEventListener('wheel', function(e){ e.preventDefault();"
    " uawh += e.defaultPrevented ? 'U-cancel' : 'U-passive'; });"
    "document.body.dispatchEvent(new Event('wheel', { bubbles: true, cancelable: true }));"
    "var uawhx = '';"
    "bpar.addEventListener('wheel', function(e){ e.preventDefault();"
    " uawhx += e.defaultPrevented ? 'E-cancel' : 'E-passive'; });"
    "bpar.dispatchEvent(new Event('wheel', { cancelable: true }));"
    "fetch('/api/aelunset?v=' + (uawh === 'U-passive' && uawhx === 'E-cancel' ? 'isunsetpassive'"
    " : uawh + '/' + uawhx));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
