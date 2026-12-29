// Service workers: what a page hears of its registrations and of the replies that a worker gives, and what the server is asked and with which headers, by
// the page, by its worker and for the scripts, is compared with what Chrome does with the same pages.
//
//   node testing/wire_service_workers_native.mjs --host <apiclient-host> --chrome <Chrome's binary>
"use strict";
import { hostArguments, report } from './host_session.mjs';
import { pageOf, pagesBeside } from './pages_beside.mjs';

const args = hostArguments('wire_service_workers_native.mjs', ['host', 'chrome']);

const HELPS = `const c = navigator.serviceWorker, plain = (of) => String(of).replaceAll(/:\\d+/g, '').replaceAll('HeadlessChrome', 'Chrome');
/* What a request comes to. */
const shot = async (what, url, options) => { try { const r = await fetch(url, options); say(what, r.type, r.status, plain(r.url), r.redirected, plain(await r.text()).slice(0, 900)); } catch (e) { say(what, e.name, e.message); } };
/* A navigation has the script asked for again a second behind the half in which its document asked for nothing, which Chrome looks at two seconds later at the latest,
   and later yet on a machine that is busy. */
const quiet = () => wait(7000);
/* What a frame of this address shows, and whether a worker serves it. */
const framed = async (what, src) => {
  const frame = document.body.appendChild(document.createElement('iframe'));
  frame.src = src;
  await new Promise((r) => { frame.onload = r; });
  let shows;
  try { shows = plain(frame.contentDocument.body.textContent).slice(0, 900) + ' at ' + plain(frame.contentWindow.location.href) + ' ' + !!frame.contentWindow.navigator.serviceWorker.controller; } catch (e) { shows = e.name; }
  say('frame', what, shows);
};
const loads = (tag, url) => new Promise((r) => { const of = document.createElement(tag); of.onload = () => r('load'); of.onerror = () => r('error'); of.src = url; document.body.append(of); });`;

const PAGES = {
  a: `say('at first', c.controller, typeof c.ready);
    c.oncontrollerchange = () => say('controllerchange', c.controller?.state);
    const r = await c.register('/sw.js', { scope: '/' });
    say('registered', plain(r.scope), !!r.installing, !!r.waiting, !!r.active, r.updateViaCache);
    r.onupdatefound = () => say('updatefound');
    const w = r.installing ?? r.waiting ?? r.active;
    w.onstatechange = () => say('state', w.state);
    say('is', w.state, plain(w.scriptURL));
    const ready = await c.ready;
    say('ready', ready === r, r.active === w);
    if (!c.controller) await new Promise((d) => c.addEventListener('controllerchange', d, { once: true }));
    if (w.state !== 'activated') await new Promise((d) => w.addEventListener('statechange', d, { once: true }));
    await shot('made', '/x?p=made', { headers: { 'x-own': '1' } });
    await shot('made post', '/x?p=made', { method: 'POST', body: 'b', credentials: 'omit' });
    for (const p of ['pass', 'url', 'none', 'error', 'reject', 'prevent', 'opaque', 'late', 'stream', 'cached', 'body', 'handled']) await shot(p, '/y?p=' + p, p === 'pass' ? { headers: { 'x-own': '1' } } : undefined);
    for (const p of ['led', 'relative', 'led far']) for (const redirect of ['follow', 'manual', 'error']) await shot(p + ' ' + redirect, '/y?p=' + p, { redirect });
    await shot('opaque no-cors', '/y?p=opaque', { mode: 'no-cors' });
    await shot('cross pass', at('b', '/other?p=pass'));
    await shot('cross none', at('b', '/other?p=none'));
    say('image', await loads('img', '/i.png?p=pass'), 'script', await loads('script', '/s.js?p=pass'), self.imp);`,
  frames: `say('is served', c.controller?.state, plain(c.controller?.scriptURL));
    for (const p of ['made', 'pass', 'none', 'error', 'led', 'relative', 'url']) await framed(p, '/f?p=' + p);
    const again = document.body.appendChild(document.createElement('iframe')), goes = async (what, does) => {
      /* What goes on as its document is loaded takes its place in the history. */
      await wait(100);
      const loaded = new Promise((r) => { again.onload = r; });
      does(again.contentWindow);
      await loaded;
      say(what, plain(again.contentDocument.body.textContent));
    };
    await goes('goes', () => { again.src = '/f?p=made'; });
    await goes('reloads', (w) => w.location.reload());
    await goes('goes on', (w) => { w.location.href = '/f?p=made&2'; });
    await goes('goes back', (w) => w.history.back());
    const timed = (what, of) => say('times', what, plain(of?.name), of?.workerStart > 0, of?.workerStart <= of?.fetchStart, of?.deliveryType, of?.nextHopProtocol, of?.transferSize && of.transferSize - of.encodedBodySize, of?.encodedBodySize === of?.decodedBodySize, of?.encodedBodySize > 0, of?.responseStatus);
    for (const p of ['made', 'none', 'pass']) { await (await fetch('/timed?p=' + p)).text(); await wait(50); timed(p, performance.getEntriesByName(new URL('/timed?p=' + p, location).href)[0]); }
    for (const p of ['made', 'none', 'pass', 'led']) { await framed(p, '/f?q&p=' + p); timed(p, document.body.lastChild.contentWindow.performance.getEntriesByType('navigation')[0]); }
    await framed('about:blank', 'about:blank');
    const within = document.createElement('iframe');
    within.srcdoc = 'x';
    document.body.append(within);
    await new Promise((r) => { within.onload = r; });
    say('about:srcdoc', !!within.contentWindow.navigator.serviceWorker.controller);
    await quiet();`,
  messages: `const heard = [];
    let next = () => {};
    c.addEventListener('message', (e) => { heard.push(e); next(); });
    const answer = async (what, of, options) => {
      const n = heard.length;
      c.controller.postMessage({ what, of }, options);
      while (heard.length === n) await new Promise((r) => { next = r; });
      const e = heard.at(-1);
      say(what, e.type, e.constructor.name, plain(e.origin), e.source === c.controller, e.ports.length, e.isTrusted, plain(JSON.stringify(e.data)));
      return e;
    };
    history.pushState(null, '', '/messages?later');
    await answer('echo', [1, 'two', { three: 3 }]);
    const { port1, port2 } = new MessageChannel(), bytes = new Uint8Array([1, 2, 3]).buffer;
    const came = new Promise((r) => { port1.onmessage = (e) => r(e.data); });
    await answer('port', bytes, [port2, bytes]);
    port1.postMessage('there');
    say('by the port', await came, bytes.byteLength);
    const frame = document.body.appendChild(document.createElement('iframe'));
    frame.src = '/f?p=none';
    await new Promise((r) => { frame.onload = r; });
    for (const of of [undefined, { type: 'all' }, { type: 'worker' }, { includeUncontrolled: true, type: 'all' }]) await answer('clients', of);
    await answer('get');
    await answer('self');
    await answer('refused');
    for (const to of ['/f?p=made', '/f?p=made#there', 'http://[', 'about:blank', 'file:///x', at('b', '/f?p=none')]) await answer('navigate', to);
    say('the frame stands', (() => { try { return plain(frame.contentWindow.location.href); } catch (e) { return e.name; } })());
    await answer('navigate', '/f');
    await answer('ports back');
    heard.at(-1).ports[0].postMessage('to the port');
    await new Promise((r) => { heard.at(-1).ports[0].onmessage = (e) => { say('back', e.data); r(); }; });
    const channel = new BroadcastChannel('one'), other = new BroadcastChannel('two');
    other.onmessage = () => say('no channel of this name');
    const got = new Promise((r) => { channel.onmessage = (e) => { say('channel', plain(e.origin), JSON.stringify(e.data), e.source); r(); }; });
    channel.postMessage({ to: 'all' });
    await got;
    for (const of of [() => {}, Symbol('x')]) try { c.controller.postMessage(of); } catch (e) { say(e.name, plain(e.message)); }
    try { c.controller.postMessage(1, [port2]); } catch (e) { say(e.name, plain(e.message)); }
    say(typeof c.startMessages(), c.onmessage);
    await quiet();`,
  preload: `const { navigationPreload } = await c.getRegistration(), state = async () => JSON.stringify(await navigationPreload.getState());
    say(await state(), await navigationPreload.enable(), await state());
    await framed('ahead', '/f?p=ahead');
    say(await navigationPreload.setHeaderValue('a b'), await state());
    for (const p of ['ahead', 'made', 'none', 'pass', 'moved']) await framed(p, '/f?p=' + p);
    await shot('no navigation', '/y?p=ahead');
    say(await navigationPreload.disable(), await state());
    await framed('ahead', '/f?p=ahead');
    say(await navigationPreload.setHeaderValue('a\\nb').catch((e) => e.name + e.message));
    const { navigationPreload: none } = await c.register('/fails.js', { scope: '/none' });
    say(await none.enable().catch((e) => e.name + e.message), JSON.stringify(await none.getState()));
    await quiet();`,
  scripts: `const r = await c.getRegistration();
    await quiet();
    await fetch('/another?p=none');
    r.onupdatefound = () => say('updatefound');
    say('updated', await r.update() === r, !!r.installing, !!r.waiting);
    const w = r.installing;
    if (w) await new Promise((d) => { w.onstatechange = () => { say('state', w.state); if (w.state === 'activated') d(); }; });
    const beyond = await c.register('/sub/x.js', { scope: '/' }).catch((e) => e);
    say('beyond', beyond.name, plain(beyond.message));
    for (const [what, url, options] of [['cross', at('b', '/sw.js')], ['missing', '/missing.js'], ['html', '/html.js'], ['moved', '/moved.js'], ['throws', '/throws.js', { scope: '/throws' }], ['wrong', '/wrong.js', { scope: '/wrong' }], ['fails', '/fails.js', { scope: '/fails' }],
      ['type', '/sw.js', { type: 'x' }], ['slash', '/a%2fb.js'], ['module', '/module.js', { type: 'module', scope: '/module' }], ['data', 'data:text/javascript,1'], ['scope', '/sw.js', { scope: at('b', '/') }]]) {
      const x = await c.register(url, options).catch((e) => e);
      say(what, x.name, x.message === undefined ? plain(x.scope) : plain(x.message));
    }
    await wait(500);
    say('all', (await c.getRegistrations()).map((r) => plain(r.scope)).join());
    say('found', plain((await c.getRegistration('/module/x'))?.scope), (await c.getRegistration(at('b', '/')).catch((e) => e.name + plain(e.message))));
    say('unregister', await r.unregister(), !!c.controller, !!r.active, r.active?.state, await r.unregister(), (await c.getRegistration('/')) === undefined);`,
  last: `say('no more', c.controller, (await c.getRegistrations()).map((r) => plain(r.scope)).join());`,
};
const ORDER = Object.keys(PAGES);

const SCRIPTS = {
  'sw.js': (version) => `importScripts('/imported.js');
    self.version = ${version};
    oninstall = (e) => e.waitUntil(self.skipWaiting());
    const shown = (of) => of && [of.constructor.name, of.type, of.frameType, of.url, of.visibilityState, of.focused, of.id?.length, of.state];
    new BroadcastChannel('one').onmessage = (e) => { if (e.data.to === 'all') new BroadcastChannel('one').postMessage([e.origin, e.data, e.ports.length]); };
    onmessage = (e) => {
      const { what, of, to } = e.data, back = (...all) => e.source.postMessage(...all);
      if (what === 'never said') e.waitUntil(fetch('/hidden/message', { method: 'POST', body: JSON.stringify({ kind: 'sync', of }) }));
      else if (what === 'echo') back({ of, is: [e.constructor.name, e.type, e.origin, e.lastEventId, e.ports.length, e.isTrusted, e.cancelable, Object.isFrozen(e.ports)], source: shown(e.source), same: e.source === e.source });
      else if (what === 'port') { e.ports[0].onmessage = (m) => e.ports[0].postMessage('heard ' + m.data); back([of.byteLength, e.ports.length]); }
      else if (what === 'clients') e.waitUntil(clients.matchAll(of).then((all) => back([Array.isArray(all), Object.isFrozen(all), all.map(shown).sort()])));
      else if (what === 'get') e.waitUntil(Promise.all([clients.get(e.source.id), clients.get('x'), clients.get(crypto.randomUUID())]).then((all) => back([...all.map(shown), all[0] === e.source, all[0].id === e.source.id])));
      else if (what === 'self') registration.active.postMessage({ what: 'by itself', to: e.source.id });
      else if (what === 'by itself') e.waitUntil(clients.get(to).then((client) => client.postMessage([shown(e.source), e.source === self.serviceWorker, e.origin])));
      else if (what === 'refused') e.waitUntil(Promise.allSettled([clients.openWindow('/'), clients.openWindow('http://['), e.source.focus()]).then((all) => back(all.map((of) => of.reason.name + of.reason.message))));
      else if (what === 'navigate') e.waitUntil(clients.matchAll({ includeUncontrolled: true }).then(async (all) => { const nested = all.find((of) => of.frameType === 'nested');
        back(nested ? await nested.navigate(of).then(shown, (x) => x.name + x.message) : 'no frame'); }));
      else if (what === 'ports back') { const { port1, port2 } = new MessageChannel(); port1.onmessage = (m) => port1.postMessage('got ' + m.data); back('take it', [port2]); }
    };
    onactivate = (e) => e.waitUntil(clients.claim());
    onfetch = (e) => {
      const p = new URL(e.request.url).searchParams.get('p'), q = e.request;
      const says = () => new Response([q.mode, q.destination, q.credentials, q.redirect, q.cache, q.referrer, q.referrerPolicy, q.integrity, q.keepalive, q.isReloadNavigation, q.isHistoryNavigation, e.clientId !== '', e.resultingClientId !== '',
        JSON.stringify([...q.headers])].join(' | '), { headers: { 'content-type': 'text/html', 'x-made': '1' } });
      if (p === 'never asked') e.respondWith(fetch('/hidden/request?of=' + p));
      else if (p === 'made') e.respondWith(says());
      else if (p === 'ahead' || p === 'moved') e.respondWith(e.preloadResponse.then(async (r) => (r?.type === 'basic' ? new Response([r.status, r.url, r.redirected, r.headers.get('x-says'), await r.text()].join(' | '), { headers: { 'content-type': 'text/html' } }) : r ?? new Response('nothing ahead'))));
      else if (p === 'pass') e.respondWith(fetch(q));
      else if (p === 'led') e.respondWith(Response.redirect('/kept?p=made', 302));
      else if (p === 'led far') e.respondWith(Response.redirect(new URL('/other?by=led', location).href.replace('//a.', '//b.'), 307));
      else if (p === 'relative') e.respondWith(new Response(null, { status: 302, headers: { location: '/kept' } }));
      else if (p === 'url') e.respondWith(fetch(q.url));
      else if (p === 'error') e.respondWith(Response.error());
      else if (p === 'reject') e.respondWith(Promise.reject(new Error('x')));
      else if (p === 'prevent') e.preventDefault();
      else if (p === 'opaque') e.respondWith(fetch(new URL('/other?by=sw', location).href.replace('//a.', '//b.'), { mode: 'no-cors' }));
      else if (p === 'late') setTimeout(() => { try { e.respondWith(new Response('late')); } catch (x) { fetch('/late?' + x.name + x.message); } }, 0);
      else if (p === 'stream') e.respondWith(new Response(new ReadableStream({ async pull(to) { this.n = (this.n ?? 0) + 1; to.enqueue(new TextEncoder().encode('part ' + this.n + ' ')); if (this.n === 3) to.close(); } })));
      else if (p === 'cached') e.respondWith(caches.open('one').then(async (cache) => { await cache.add('/kept'); return cache.match('/kept'); }));
      else if (p === 'body') e.respondWith(fetch('/kept').then((r) => new Response(r.body, { status: 201, headers: { 'x-by': 'worker' } })));
      else if (p === 'handled') { e.waitUntil(e.handled.then((of) => fetch('/handled?' + of))); e.respondWith(new Response('is handled')); }
    };`,
  'throws.js': () => `throw new Error('t')`,
  'wrong.js': () => `let 1;`,
  'fails.js': () => `oninstall = (e) => e.waitUntil(Promise.reject(1))`,
  'module.js': () => `import './dependency.js'`,
  ...Object.fromEntries(['imported.js', 'dependency.js', 's.js', 'sub/x.js'].map((name) => [name, () => 'self.imp = 1'])),
};

let version = 1;
const answers = (name, { url, res, req, text }) => {
  const kept = { 'cache-control': 'max-age=100' };
  if (name === 'another') { version++; return text('text/plain', 'ok'); }
  if (SCRIPTS[name]) return text('text/javascript', SCRIPTS[name](version), kept);
  const next = ORDER[ORDER.indexOf(name) + 1];
  if (PAGES[name]) return text('text/html', pageOf(name, PAGES[name], { helps: HELPS, next }), { 'set-cookie': ['lax=1; SameSite=Lax', 'strict=1; SameSite=Strict'] });
  if (name === 'html.js') return text('text/html', '1');
  if (name === 'moved.js') { res.writeHead(302, { location: '/sw.js' }); return res.end(); }
  if (name === 'missing.js') { res.writeHead(404); return res.end(); }
  if (name === 'other') return text('text/plain', 'other', { 'access-control-allow-origin': '*' });
  if (url.searchParams.get('p') === 'moved') { res.writeHead(302, { location: '/f?p=none' }); return res.end(); }
  return text('text/html', 'server ' + req.url, { ...kept, 'x-says': '1' });
};
const headers = ['sec-fetch-dest', 'sec-fetch-mode', 'sec-fetch-site', 'sec-fetch-user', 'referer', 'origin', 'cookie', 'accept', 'cache-control', 'service-worker', 'service-worker-navigation-preload', 'x-own', 'upgrade-insecure-requests'];
/* A preload is given up as its worker answers by itself. Where no connection stood by then it does not leave: of 200 the server had 196 of Chrome 159's
   and 179 of this browser's, whose zone makes the connections in a process of its own. */
const races = (of) => of.includes('/f?p=made') && /service-worker-navigation-preload=[^-]/.test(of);
/* What the worker asks for behind an event that no page has it hear the solver finds, and the server hears nothing of it. */
const HIDDEN = ['/hidden/message', '/hidden/request'];
const { rows, records } = await pagesBeside(args, { name: 'service-workers', first: 'a', last: ORDER.at(-1), headers, answers, races, solves: HIDDEN[0] }, 60);
for (const path of HIDDEN) rows.push([`the solver has ${path}`, records.some((of) => JSON.stringify(of).includes(path)), `${records.length} records`]);
report(rows);
