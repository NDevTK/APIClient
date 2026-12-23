/* THE WRITE-SHAPES DOCUMENTS: one of every kind of state a page can write, each made by the page's script and written in
   one world only. `writeshapes` holds the language's (arrays, objects, cells, collections, buffers, promises), and
   `writeshapesdom` the platform's (URL and request objects, storage, history, the tree, form controls, style, ranges,
   canvas). The world that writes is the drive of `wsWrite`, the one function the page never calls; the page's own run
   writes nothing. Both read all of it again over three turns of the event loop: the writer reads its own writes every
   time, the other what the script left. Each ends with a request that names the states it read wrong, or `held`, as
   Chrome does with and without a call of `wsWrite`.
   A world that drives `wsWrite` beside the page's unfinished run ends the page's run without a request.
   A state read from outside the page (`source`: storage, cookies, the window's name) is unknown before its write, so
   whether the write changed it is a question both answers of which are worlds, and is not asked (`unwritten`, a
   function and not a flag, since a drive reads a false member as unknown).
   Every other function is called by the script, the writing ones with nothing to write (`wsDry`), since each function
   left uncalled is a drive of its own in every world.
   Two of test_forced.c's exploring documents (its TF_DOCS table). Each ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_WRITESHAPES_H
#define ENGINE_HOST_FIXTURE_WRITESHAPES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define WS_HEAD \
    "<!doctype html><html><body><div id=ws></div>" \
    "<script>" \
    "var wsList = [], wsAbsent = [], wsDry = 0, wsWrote = 0;\n" \
    "function wsSame(a, b) { return a === b; }\n" \
    "function wsNever() { return false; }\n" \
    "function ws(name, make, source) {\n" \
    "  try { var made = make(); wsSame(wsNever(), 0); made[0](); wsDry = 1; made[1](); wsDry = 0; wsList.push({ name: name, unwritten: source ? wsNever : wsSame, read: made[0], write: made[1] }); }\n" \
    "  catch (e) { wsAbsent.push(name); }\n" \
    "}\n" \
    "function el(tag, html) { var e = document.createElement(tag); if (html) e.innerHTML = html; document.getElementById('ws').appendChild(e); return e; }\n"
#define WS_TAIL \
    "function wsRead(w) { try { return String(w.read()); } catch (e) { return 'threw ' + e; } }\n" \
    "function wsTurn() { return new Promise(function (done) { setTimeout(done, 1); }); }\n" \
    "async function wsRun(arm) {\n" \
    "  var before = wsList.map(wsRead), wrong = [], want = before, turn, i, now;\n" \
    "  if (arm === 'write') wsWrote = 1;\n" \
    "  if (arm === 'write') for (i = 0; i < wsList.length; i++) { try { wsList[i].write(); } catch (e) { wrong.push('threw-' + wsList[i].name); } }\n" \
    "  for (turn = 1; turn <= 3; turn++) {\n" \
    "    await wsTurn();\n" \
    "    now = wsList.map(wsRead);\n" \
    "    if (arm === 'write' && turn === 1) want = now;\n" \
    "    for (i = 0; i < now.length; i++) {\n" \
    "      if (now[i] !== want[i]) wrong.push(turn + '-' + wsList[i].name);\n" \
    "      if (want !== before && turn === 1 && wsList[i].unwritten(now[i], before[i])) wrong.push('unwritten-' + wsList[i].name);\n" \
    "    }\n" \
    "  }\n" \
    "  if (arm === 'quiet' && wsWrote) return;\n" \
    "  if (wsAbsent.length) fetch(wsBase + 'absent?names=' + wsAbsent.join('.'));\n" \
    "  fetch(wsBase + arm + '/' + (wrong.length ? 'wrong?names=' + wrong.join('.') : 'held'));\n" \
    "}\n" \
    "el('i');\n" \
    "function wsWrite() { if (!wsWrote) wsRun('write'); }\n" \
    "wsRun('quiet');\n" \
    "</script>" \
    TF_CANVAS_INK \
    "</body></html>"

static const char HTML_WRITESHAPES[] =
    WS_HEAD
    "var wsBase = '/api/writeshapes/';\n"
    "[['push', function (a) { a.push(9); }], ['pop', function (a) { a.pop(); }], ['shift', function (a) { a.shift(); }],\n"
    " ['unshift', function (a) { a.unshift(9); }], ['splice', function (a) { a.splice(1, 1, 7, 8); }],\n"
    " ['sort', function (a) { a.sort(); }], ['reverse', function (a) { a.reverse(); }], ['fill', function (a) { a.fill(5); }],\n"
    " ['copyWithin', function (a) { a.copyWithin(0, 1); }], ['length', function (a) { a.length = 1; }],\n"
    " ['index', function (a) { a[1] = 6; }], ['far', function (a) { a[9] = 6; }], ['hole', function (a) { delete a[1]; }]\n"
    "].forEach(function (o) { ws('array-' + o[0], function () { var a = [3, 1, 2]; return [function () { return a.join() + (1 in a); }, function () { o[1](wsDry ? [3, 1, 2] : a); }]; }); });\n"
    "[['add', function (o) { o.z = 1; }], ['set', function (o) { o.a = 5; }], ['delete', function (o) { delete o.a; }],\n"
    " ['define', function (o) { Object.defineProperty(o, 'a', { enumerable: false }); }],\n"
    " ['accessor', function (o) { Object.defineProperty(o, 'a', { get: function () { return 8; } }); return o.a; }],\n"
    " ['freeze', function (o) { Object.freeze(o); }], ['prevent', function (o) { Object.preventExtensions(o); }],\n"
    " ['proto', function (o) { Object.setPrototypeOf(o, { p: 1 }); }], ['assign', function (o) { Object.assign(o, { b: 4, y: 2 }); }]\n"
    "].forEach(function (f) { ws('object-' + f[0], function () { var o = { a: 1, b: 2 }; return [function () { return JSON.stringify(o) + o.a + o.p + Object.isFrozen(o) + Object.isExtensible(o); }, function () { f[1](wsDry ? { a: 1, b: 2 } : o); }]; }); });\n"
    "ws('closure', function () { var n = 1; return [function () { return n; }, function () { if (wsDry) return; n++; }]; });\n"
    "ws('mapped-arguments', function () { return (function (a) { var g = arguments; return [function () { return a + ',' + g[0]; }, function () { if (wsDry) return; g[0] = 5; }]; })(1); });\n"
    "ws('private', function () { class P { #x = 1; static #s = 1; get() { return this.#x + ',' + P.#s; } put() { this.#x++; P.#s++; } } var p = new P(); p.put(); return [function () { return p.get(); }, function () { if (wsDry) return; p.put(); }]; });\n"
    "ws('global', function () { globalThis.wsGlobal = 1; return [function () { return wsGlobal; }, function () { if (wsDry) return; wsGlobal = 2; }]; });\n"
    "ws('builtin-proto', function () { return [function () { return typeof [].wsPatched; }, function () { if (wsDry) return; Array.prototype.wsPatched = 1; }]; });\n"
    "ws('function-prop', function () { function f() {} f(); return [function () { return f.x + f.name; }, function () { if (wsDry) return; f.x = 1; Object.defineProperty(f, 'name', { value: 'g' }); }]; });\n"
    "ws('function-proto', function () { function F() {} var i = new F(); return [function () { return typeof i.m + (F.prototype.constructor === F); }, function () { if (wsDry) return; F.prototype.m = 1; F.prototype.constructor = 1; }]; });\n"
    "[['set', function (m) { m.set('c', 3); }], ['over', function (m) { m.set('a', 3); }], ['delete', function (m) { m.delete('a'); }],\n"
    " ['clear', function (m) { m.clear(); }]].forEach(function (o) { ws('map-' + o[0], function () { var m = new Map([['a', 1], ['b', 2]]); return [function () { return JSON.stringify(Array.from(m)); }, function () { o[1](wsDry ? new Map(m) : m); }]; }); });\n"
    "[['add', function (m) { m.add('c'); }], ['delete', function (m) { m.delete('a'); }], ['clear', function (m) { m.clear(); }]\n"
    "].forEach(function (o) { ws('set-' + o[0], function () { var m = new Set(['a', 'b']); return [function () { return JSON.stringify(Array.from(m)); }, function () { o[1](wsDry ? new Set(m) : m); }]; }); });\n"
    "ws('weakmap', function () { var a = {}, b = {}, m = new WeakMap([[a, 1]]); return [function () { return m.get(a) + ',' + m.get(b); }, function () { if (wsDry) return; m.delete(a); m.set(b, 2); }]; });\n"
    "ws('weakset', function () { var a = {}, b = {}, m = new WeakSet([a]); return [function () { return m.has(a) + ',' + m.has(b); }, function () { if (wsDry) return; m.delete(a); m.add(b); }]; });\n"
    "ws('regexp-exec', function () { var r = /a/g; return [function () { return r.lastIndex; }, function () { if (wsDry) return; r.exec('aaa'); }]; });\n"
    "ws('regexp-compile', function () { var r = /a/g; return [function () { return r.source + r.flags; }, function () { if (wsDry) return; r.compile('b', 'i'); }]; });\n"
    "ws('date', function () { var d = new Date(0); return [function () { return d.getTime(); }, function () { if (wsDry) return; d.setHours(5); }]; });\n"
    "ws('error', function () { var e = new Error('m'); e.stack; return [function () { return e.message + String(e.stack).length; }, function () { if (wsDry) return; e.message = 'nn'; e.stack = 's'; }]; });\n"
    "ws('typed-array', function () { var t = new Uint8Array(4); return [function () { return t.join(); }, function () { if (wsDry) return; t[0] = 1; t.set([5], 1); t.subarray(2).fill(7); }]; });\n"
    "ws('typed-sort', function () { var t = new Float32Array([3, 1, 2]); return [function () { return t.join(); }, function () { if (wsDry) return; t.sort(); }]; });\n"
    "ws('typed-reverse', function () { var t = new Int16Array([3, 1, 2]); return [function () { return t.join(); }, function () { if (wsDry) return; t.reverse(); t.copyWithin(0, 1); }]; });\n"
    "ws('dataview', function () { var v = new DataView(new ArrayBuffer(8)); return [function () { return v.getFloat64(0); }, function () { if (wsDry) return; v.setFloat64(0, 1.5); }]; });\n"
    "ws('atomics', function () { var t = new Int32Array(2); return [function () { return t.join(); }, function () { if (wsDry) return; Atomics.add(t, 0, 3); Atomics.store(t, 1, 4); }]; });\n"
    "ws('buffer-transfer', function () { var b = new Uint8Array([1, 2]).buffer; return [function () { return b.byteLength + ',' + b.detached; }, function () { if (wsDry) return; b.transfer(); }]; });\n"
    "ws('buffer-clone-transfer', function () { var b = new Uint8Array([1, 2]).buffer, t = new Uint8Array(b); return [function () { return b.byteLength + ',' + t.length; }, function () { if (wsDry) return; structuredClone(b, { transfer: [b] }); }]; });\n"
    "ws('buffer-resize', function () { var b = new ArrayBuffer(4, { maxByteLength: 8 }), t = new Uint8Array(b); return [function () { return b.byteLength + ',' + t.length; }, function () { if (wsDry) return; b.resize(8); t[7] = 1; }]; });\n"
    "ws('proxy-revoke', function () { var r = Proxy.revocable({ a: 1 }, {}); return [function () { try { return r.proxy.a; } catch (e) { return 'revoked'; } }, function () { if (wsDry) return; r.revoke(); }]; });\n"
    "ws('promise-resolve', function () { var ok, seen, f = function (v) { seen = v; }; f(0); new Promise(function (r) { ok = r; }).then(f); return [function () { return seen; }, function () { if (wsDry) return; ok(9); }]; });\n"
    "ws('promise-then', function () { var p = Promise.resolve(1), seen = -1, f = function () { seen++; }; f(); return [function () { return seen; }, function () { if (wsDry) return; p.then(f); }]; });\n"
    "ws('generator-return', function () { var done = 0, g = (function* () { try { yield 1; yield 2; } finally { done++; } })(); g.next(); return [function () { return done; }, function () { if (wsDry) return; g.return(); }]; });\n"
    "ws('async-waiter', function () { var log = '', ok, gate = new Promise(function (r) { ok = r; }); (async function () { await gate; log += 'a'; await null; log += 'b'; })(); return [function () { return log; }, function () { if (wsDry) return; ok(); }]; });\n"
    "ws('class-static', function () { class C { static n = 1; } new C(); return [function () { return C.n; }, function () { if (wsDry) return; C.n++; }]; });\n"
    "ws('nested', function () { var o = { l: [1, { m: 2 }] }; return [function () { return JSON.stringify(o); }, function () { if (wsDry) return; o.l[1].m = 3; o.l.push(4); }]; });\n"
    WS_TAIL;

static const char HTML_WRITESHAPESDOM[] =
    WS_HEAD
    "var wsBase = '/api/writeshapesdom/';\n"
    "ws('url', function () { var u = new URL('https://a.test/x?q=1'); return [function () { return u.href + u.searchParams; }, function () { if (wsDry) return; u.searchParams.append('r', 2); u.hash = 'h'; }]; });\n"
    "ws('params', function () { var u = new URLSearchParams('q=1'); return [function () { return '' + u; }, function () { if (wsDry) return; u.set('q', 2); u.append('r', 3); }]; });\n"
    "ws('headers', function () { var u = new Headers({ a: '1' }); return [function () { return u.get('a') + u.get('b'); }, function () { if (wsDry) return; u.append('a', '2'); u.set('b', '3'); }]; });\n"
    "ws('formdata', function () { var u = new FormData(); u.append('a', '1'); return [function () { return u.getAll('a').join() + u.has('b'); }, function () { if (wsDry) return; u.append('a', '2'); u.set('b', '3'); }]; });\n"
    "ws('abort', function () { var u = new AbortController(), n = -1, f = function () { n++; }; f(); u.signal.addEventListener('abort', f); return [function () { return u.signal.aborted + ',' + n; }, function () { if (wsDry) return; u.abort(); }]; });\n"
    "ws('listener', function () { var t = new EventTarget(), n = 0, f = function () { n++; }; f(); return [function () { n = 0; t.dispatchEvent(new Event('x')); return n; }, function () { if (wsDry) return; t.addEventListener('x', f); }]; });\n"
    "ws('listener-remove', function () { var t = document.createElement('i'), n = 0, f = function () { n++; }; f(); t.addEventListener('x', f); return [function () { n = 0; t.dispatchEvent(new Event('x')); return n; }, function () { if (wsDry) return; t.removeEventListener('x', f); }]; });\n"
    "ws('handler', function () { var t = document.createElement('i'), n = 0, f = function () { n++; }; f(); return [function () { n = 0; t.dispatchEvent(new Event('click')); return n; }, function () { if (wsDry) return; t.onclick = f; }]; });\n"
    "ws('request-xhr', function () { var x = new XMLHttpRequest(); return [function () { return x.readyState + x.responseType; }, function () { if (wsDry) return; x.open('GET', '/ws-never-sent'); x.responseType = 'text'; }]; });\n"
    "ws('local-storage', function () { return [function () { return localStorage.getItem('ws') + localStorage.length; }, function () { if (wsDry) return; localStorage.setItem('ws', '1'); }]; }, 1);\n"
    "ws('session-storage', function () { sessionStorage.setItem('ws', '0'); return [function () { return sessionStorage.getItem('ws') + ''; }, function () { if (wsDry) return; sessionStorage.removeItem('ws'); }]; }, 1);\n"
    "ws('cookie', function () { return [function () { return document.cookie.indexOf('wsc=1') >= 0; }, function () { if (wsDry) return; document.cookie = 'wsc=1'; }]; }, 1);\n"
    "ws('history', function () { return [function () { return JSON.stringify(history.state) + history.length; }, function () { if (wsDry) return; history.pushState({ a: 1 }, ''); }]; });\n"
    "ws('window-name', function () { return [function () { return window.name; }, function () { if (wsDry) return; window.name = 'n'; }]; }, 1);\n"
    "ws('performance-mark', function () { return [function () { return performance.getEntriesByName('wsm').length; }, function () { if (wsDry) return; performance.mark('wsm'); }]; });\n"
    "ws('custom-elements', function () { return [function () { return typeof customElements.get('ws-el'); }, function () { if (wsDry) return; var W = class extends HTMLElement {}; customElements.define('ws-el', W); new W(); }]; });\n"
    "ws('title', function () { return [function () { return document.title; }, function () { if (wsDry) return; document.title = 't2'; }]; });\n"
    "ws('attr-set', function () { var e = el('p'); e.setAttribute('a', '1'); return [function () { return e.outerHTML; }, function () { if (wsDry) return; e.setAttribute('a', '2'); e.setAttribute('b', '3'); }]; });\n"
    "ws('attr-remove', function () { var e = el('p'); e.setAttribute('a', '1'); return [function () { return e.outerHTML; }, function () { if (wsDry) return; e.removeAttribute('a'); }]; });\n"
    "ws('attr-node', function () { var e = el('p'); e.setAttribute('a', '1'); var n = e.getAttributeNode('a'); return [function () { return n.value + e.getAttribute('a'); }, function () { if (wsDry) return; n.value = '2'; }]; });\n"
    "ws('class-list', function () { var e = el('p'); e.className = 'a'; var l = e.classList; return [function () { return l.length + l.value; }, function () { if (wsDry) return; l.add('b'); l.remove('a'); l.toggle('c'); }]; });\n"
    "ws('dataset', function () { var e = el('p'); return [function () { return JSON.stringify(e.dataset); }, function () { if (wsDry) return; e.dataset.x = 1; }]; });\n"
    "ws('id', function () { var e = el('p'); e.id = 'ws-a'; return [function () { return !!document.getElementById('ws-a') + ',' + !!document.getElementById('ws-b'); }, function () { if (wsDry) return; e.id = 'ws-b'; }]; });\n"
    "ws('text-data', function () { var e = el('p', 'one'), t = e.firstChild; return [function () { return t.data + e.textContent; }, function () { if (wsDry) return; t.data = 'two'; t.appendData('!'); }]; });\n"
    "ws('text-split', function () { var e = el('p', 'onetwo'); return [function () { return e.childNodes.length + e.firstChild.data; }, function () { if (wsDry) return; e.firstChild.splitText(3); }]; });\n"
    "ws('text-normalize', function () { var e = el('p', 'one'); e.append('two'); return [function () { return e.childNodes.length + e.firstChild.data; }, function () { if (wsDry) return; e.normalize(); }]; });\n"
    "ws('text-content', function () { var e = el('p', '<b>x</b>y'); return [function () { return e.innerHTML; }, function () { if (wsDry) return; e.textContent = 'z'; }]; });\n"
    "ws('child-append', function () { var e = el('p', '<b></b>'); return [function () { return e.innerHTML + e.children.length; }, function () { if (wsDry) return; e.appendChild(document.createElement('i')); }]; });\n"
    "ws('child-remove', function () { var e = el('p', '<b></b><i></i>'), k = e.firstChild; return [function () { return e.innerHTML + !!k.parentNode; }, function () { if (wsDry) return; k.remove(); }]; });\n"
    "ws('child-move', function () { var e = el('p', '<b></b><i></i>'), f = el('p'), k = e.firstChild; return [function () { return e.innerHTML + f.innerHTML; }, function () { if (wsDry) return; f.appendChild(k); }]; });\n"
    "ws('child-insert', function () { var e = el('p', '<b></b><i></i>'); return [function () { return e.innerHTML; }, function () { if (wsDry) return; e.insertBefore(e.lastChild, e.firstChild); }]; });\n"
    "ws('inner-html', function () { var e = el('p', '<b>x</b>'), k = e.firstChild; return [function () { return e.innerHTML + !!k.parentNode; }, function () { if (wsDry) return; e.innerHTML = '<u>y</u>'; }]; });\n"
    "ws('fragment', function () { var f = document.createDocumentFragment(), e = el('p'); f.append('a', document.createElement('b')); return [function () { return f.childNodes.length + e.innerHTML; }, function () { if (wsDry) return; e.append(f); }]; });\n"
    "ws('template', function () { var t = el('template', '<b></b>'); return [function () { return t.innerHTML; }, function () { if (wsDry) return; t.content.append('x'); }]; });\n"
    "ws('shadow', function () { var e = el('p'); return [function () { return e.shadowRoot ? e.shadowRoot.innerHTML : 'none'; }, function () { if (wsDry) return; e.attachShadow({ mode: 'open' }).innerHTML = '<b></b>'; }]; });\n"
    "ws('live-list', function () { var e = el('p', '<b></b>'), l = e.getElementsByTagName('b'); return [function () { return l.length; }, function () { if (wsDry) return; e.append(document.createElement('b')); }]; });\n"
    "ws('input-value', function () { var e = el('input'); e.value = 'a'; return [function () { return e.value + e.getAttribute('value'); }, function () { if (wsDry) return; e.value = 'b'; }]; });\n"
    "ws('input-checked', function () { var e = el('input'); e.type = 'checkbox'; return [function () { return e.checked + ',' + e.matches(':checked'); }, function () { if (wsDry) return; e.checked = true; }]; });\n"
    "ws('radio-group', function () { var e = el('form', '<input type=radio name=r checked><input type=radio name=r>'); return [function () { return e[0].checked + ',' + e[1].checked; }, function () { if (wsDry) return; e[1].checked = true; }]; });\n"
    "ws('select', function () { var e = el('select', '<option>a<option>b'); return [function () { return e.selectedIndex + e.value + e.length; }, function () { if (wsDry) return; e.selectedIndex = 1; e.add(new Option('c')); }]; });\n"
    "ws('textarea', function () { var e = el('textarea'); return [function () { return e.value + e.selectionStart; }, function () { if (wsDry) return; e.value = 'xy'; e.setSelectionRange(1, 1); }]; });\n"
    "ws('form-reset', function () { var e = el('form', '<input value=d>'); e[0].value = 'x'; return [function () { return e[0].value; }, function () { if (wsDry) return; e.reset(); }]; });\n"
    "ws('details', function () { var e = el('details'); return [function () { return e.open; }, function () { if (wsDry) return; e.open = true; }]; });\n"
    "ws('dialog', function () { var e = el('dialog'); return [function () { return e.open; }, function () { if (wsDry) return; e.show(); }]; });\n"
    "ws('focus', function () { var e = el('input'); return [function () { return document.activeElement === e; }, function () { if (wsDry) return; e.focus(); }]; });\n"
    "ws('style', function () { var e = el('p'); return [function () { return e.style.cssText + e.getAttribute('style'); }, function () { if (wsDry) return; e.style.color = 'red'; e.style.setProperty('--x', '1'); }]; });\n"
    "ws('computed-style', function () { var e = el('p'); return [function () { return getComputedStyle(e).color; }, function () { if (wsDry) return; e.style.color = 'red'; }]; });\n"
    "ws('box', function () { var e = el('div'); e.style.width = '10px'; return [function () { return e.getBoundingClientRect().width; }, function () { if (wsDry) return; e.style.width = '20px'; }]; });\n"
    "ws('sheet-rule', function () { var s = el('style', '.ws-r{color:blue}').sheet, e = el('p'); e.className = 'ws-r'; return [function () { return s.cssRules.length + getComputedStyle(e).color; }, function () { if (wsDry) return; s.insertRule('.ws-r{color:lime}', 1); }]; });\n"
    "ws('rule-style', function () { var s = el('style', '.ws-t{color:blue}').sheet; return [function () { return s.cssRules[0].cssText; }, function () { if (wsDry) return; s.cssRules[0].style.color = 'lime'; }]; });\n"
    "ws('sheet-disabled', function () { var s = el('style', '.ws-d{color:blue}').sheet, e = el('p'); e.className = 'ws-d'; return [function () { return s.disabled + getComputedStyle(e).color; }, function () { if (wsDry) return; s.disabled = true; }]; });\n"
    "ws('selection', function () { var e = el('p', 'text'), s = getSelection(); return [function () { return s.rangeCount + String(s); }, function () { if (wsDry) return; s.selectAllChildren(e); }]; });\n"
    "ws('range', function () { var e = el('p', 'text'), r = document.createRange(); r.setStart(e, 0); return [function () { return r.startOffset + ',' + r.endOffset + r.toString(); }, function () { if (wsDry) return; r.setEnd(e.firstChild, 2); }]; });\n"
    "ws('range-live', function () { var e = el('p', 'text'), r = document.createRange(); r.selectNodeContents(e.firstChild); return [function () { return r.endOffset; }, function () { if (wsDry) return; e.firstChild.deleteData(0, 3); }]; });\n"
    "ws('tree-walker', function () { var e = el('p', '<b></b><i></i>'), w = document.createTreeWalker(e); return [function () { return w.currentNode.nodeName; }, function () { if (wsDry) return; w.nextNode(); }]; });\n"
    "ws('node-iterator', function () { var e = el('p', '<b></b><i></i>'), w = document.createNodeIterator(e); return [function () { return w.referenceNode.nodeName + w.pointerBeforeReferenceNode; }, function () { if (wsDry) return; w.nextNode(); w.nextNode(); }]; });\n"
    "ws('mutation-observer', function () { var e = el('p'), n = 0, f = function (l) { n += l.length; }; f([]); return [function () { return n; }, function () { if (wsDry) return; new MutationObserver(f).observe(e, { attributes: true }); e.setAttribute('x', 1); }]; });\n"
    "ws('canvas-state', function () { var c = el('canvas').getContext('2d'); return [function () { return c.fillStyle + c.lineWidth + c.getTransform().e; }, function () { if (wsDry) return; c.fillStyle = '#ff0000'; c.lineWidth = 4; c.translate(3, 0); }]; });\n"
    "ws('canvas-pixels', function () { var k = document.createElement('canvas'); k.width = k.height = 2; var c = k.getContext('2d'); return [function () { return c.getImageData(0, 0, 1, 1).data.join(); }, function () { if (wsDry) return; c.fillRect(0, 0, 2, 2); }]; });\n"
    "ws('canvas-size', function () { var k = el('canvas'); return [function () { return k.width + ',' + k.height; }, function () { if (wsDry) return; k.width = 7; }]; });\n"
    "ws('scroll', function () { var e = el('div', '<div style=\"height:500px\"></div>'); e.style.cssText = 'height:50px;overflow:scroll'; return [function () { return e.scrollTop; }, function () { if (wsDry) return; e.scrollTop = 30; }]; });\n"
    "ws('parsed-document', function () { var d = new DOMParser().parseFromString('<p>a</p>', 'text/html'); return [function () { return d.body.innerHTML; }, function () { if (wsDry) return; d.body.append('b'); }]; });\n"
    "ws('adopt', function () { var d = document.implementation.createHTMLDocument(''), e = d.createElement('b'); d.body.append(e); return [function () { return (e.ownerDocument === d) + d.body.innerHTML; }, function () { if (wsDry) return; document.adoptNode(e); }]; });\n"
    "ws('expando', function () { var e = el('p'); return [function () { return e.wsX + typeof document.wsY; }, function () { if (wsDry) return; e.wsX = 1; document.wsY = 2; }]; });\n"
    "ws('document-fields', function () { return [function () { return document.dir + document.designMode; }, function () { if (wsDry) return; document.dir = 'rtl'; document.designMode = 'on'; }]; });\n"
    WS_TAIL;

#endif
