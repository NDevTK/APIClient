// The static routes of service workers: what `addRoutes()` takes, which of a page's requests go past the worker or come of a cache by them, what a page
// reads of that in its timing, and what the server is asked, compared with what Chrome does with the same pages.
//
//   node testing/wire_routes_native.mjs --host <apiclient-host> --chrome <Chrome's binary>
"use strict";
import { hostArguments, report } from './host_session.mjs';
import { pageOf, pagesBeside } from './pages_beside.mjs';

const args = hostArguments('wire_routes_native.mjs', ['host', 'chrome']);

const HELPS = `const c = navigator.serviceWorker, plain = (of) => String(of).replaceAll(/:\\d+/g, '');
/* What another server says nothing of has a fetchStart that is its start, and the worker begins behind that, within one tick of the clock or not. */
const timed = (of) => of && [of.workerMatchedRouterSource, of.workerFinalRouterSource, of.workerRouterEvaluationStart > 0, of.workerCacheLookupStart > 0, of.workerMatchedSourceType === of.workerMatchedRouterSource && of.workerFinalSourceType === of.workerFinalRouterSource, of.workerStart > 0, of.workerFinalRouterSource === 'network' || !of.workerStart || (of.workerRouterEvaluationStart ? of.workerStart <= of.fetchStart : of.workerStart < of.fetchStart), of.deliveryType, of.transferSize > 0].join('|');
const shot = async (what, url, options) => { const to = new URL(url, location).href; let is; try { const r = await fetch(to, options); is = [r.type, r.status, plain(await r.text())]; } catch (e) { is = [e.name, e.message]; }
  /* What nobody reads is taken 50 ms behind its head. */
  await wait(is[0] === 'opaque' ? 300 : 30); say(what, ...is, timed(performance.getEntriesByName(to).at(-1))); };
const installed = async (url, options) => { const r = await c.register(url, options), w = r.installing ?? r.waiting ?? r.active; await new Promise((d) => { const is = () => { if (w.state === 'activated' || w.state === 'redundant') d(); }; w.addEventListener('statechange', is); is(); }); return w; };
const answers = (w) => new Promise((r) => { c.onmessage = (e) => r(e.data); w.postMessage('says'); });
const loads = (tag, url) => new Promise((r) => { const of = document.createElement(tag); of.onload = () => r('load'); of.onerror = () => r('error'); of.src = url; document.body.append(of); });
const framed = async (what, src) => { const frame = document.body.appendChild(document.createElement('iframe')); frame.src = src; await new Promise((r) => { frame.onload = r; });
  const w = frame.contentWindow; say('frame', what, plain(w.document.body.textContent), !!w.navigator.serviceWorker.controller, timed(w.performance.getEntriesByType('navigation')[0])); };`;

const PAGES = {
  a: `for (const line of await answers(await installed('/rules.js', { scope: '/rules/' }))) say(plain(line));
    for (const line of await answers(await installed('/silent.js', { scope: '/silent/' }))) say(plain(line));
    say((await installed('/refused.js', { scope: '/refused/' })).state);
    for (const line of await answers(await installed('/routes.js', { scope: '/' }))) say(plain(line));`,
  routed: `say(!!c.controller, timed(performance.getEntriesByType('navigation')[0]));
    for (const p of ['/none', '/net/x', '/net/x?q', '/net/x#h', '/NET/x', '/cached', '/cached?not', '/uncached', '/named', '/named/other', '/named/none', '/handler/x', '/both/a', '/both/b', '/either/1', '/either/2', '/other/1', '/query?a=1', '/query?a=2', '/relative/x', '/init/x', '/runs/x', '/still/x', '/last/x'])
      await shot(p, p);
    await shot('post', '/method', { method: 'POST', body: 'b' });
    await shot('get', '/method');
    await shot('put', '/method', { method: 'PUT' });
    await shot('cached post', '/cached', { method: 'POST', body: 'b' });
    await shot('same-origin', '/mode', { mode: 'same-origin' });
    await shot('cors', '/mode');
    await shot('cross', at('b', '/cross'));
    await shot('cross net', at('b', '/net/x'));
    await shot('near', '/near');
    await shot('near for another host', at('b', '/near'));
    await shot('opaque', at('b', '/opaque'), { mode: 'no-cors' });
    await shot('opaque for cors', at('b', '/opaque'));
    await shot('moves', '/moves');
    say(await loads('img', '/dest/i.png'), await loads('script', '/dest/s.js'));
    await shot('no destination', '/dest/x');
    for (const p of ['/f/net', '/f/cached', '/f/uncached', '/f/none', '/f/handler', '/f/pass', '/f/race?slow', '/f/race?quick']) await framed(p, p);`,
  caches: `await shot('of two caches', '/two');
    await shot('head', '/cached', { method: 'HEAD' });
    await shot('another header', '/vary', { headers: { 'x-own': '2' } });
    await shot('the same header', '/vary', { headers: { 'x-own': '1' } });
    await shot('a range', '/cached', { headers: { range: 'bytes=0-1' } });
    await shot('only-if-cached', '/cached', { cache: 'only-if-cached', mode: 'same-origin' });
    /* Chrome 159 has a fetchStart before the end of the redirect then. */
    say('a redirect', await (await fetch('/leads')).text());
    await shot('a redirect that is none', '/leads', { redirect: 'error' });
    await shot('a redirect by hand', '/moves', { redirect: 'manual' });
    await shot('a listener that does not answer', '/handler/pass');`,
  patterns: `for (const p of ['/h#x', '/h#y', '/h', '/sub/z', '/lower', '/LOWER', '/q?b', '/q?b=1', '/q?', '/q', '/\u00e9', '/%C3%A9', '/a%2Fb', '/u/name', '/u/name/more', '/u/', '/w/', '/w/a/b', '/opt', '/optional', '/rep/a/a/a', '/rep/a/b', '/rep']) await shot(p, p);`,
  race: `await shot('quick handler', '/race/slow?quick');
    await shot('quick server', '/race/quick?slow');
    await shot('server says no', '/race/missing?slow');
    await shot('handler passes', '/race/quick?pass');
    /* Chrome asks once more where the handler was over first. */
    say('handler passes, server says no', await (await fetch('/race/missing?pass')).text());
    await shot('handler never answers', '/race/quick?never');
    await shot('a redirect', '/race/moves?slow');
    /* Where the handler leaves a redirect, and where it is over before what it asked for came, Chrome 159 has no answer at all; WPT has the first. */
    await shot('a handler that asks for a redirect', '/race/moves?asks');
    /* The handler has the server's answer as the race has it, and either is first: in Chrome 159 the handler in 7 of 28 runs. */
    say('handler asks for a copy', (await (await fetch('/race/slow?asks copy')).text()).replace('asked: ', ''));
    await shot('handler fails', '/race/slow?fails');
    await shot('handler asks', '/race/slow?asks');
    await shot('post', '/race/quick?slow', { method: 'POST', body: 'b' });`,
  last: `const w = await installed('/silent.js', { scope: '/last' });
    say(w.state);
    for (const reg of await c.getRegistrations()) await reg.unregister();`,
};
const ORDER = Object.keys(PAGES);

const NAMES = `const said = [], keep = async (what, of) => { try { said.push(what + ': ' + await of()); } catch (e) { said.push(what + ': ' + e.name + ': ' + e.message); } };
  let late;
  onmessage = (e) => e.waitUntil((async () => { if (late) { await keep('late', () => late.addRoutes({ condition: { requestMethod: 'GET' }, source: 'network' })); late = null; } e.source.postMessage(said.splice(0)); })());`;
const SCRIPTS = {
  /* What a rule may be. */
  'rules.js': `${NAMES}
    onfetch = (e) => {};
    const net = 'network', deep = (n) => n ? { not: deep(n - 1) } : { requestMethod: 'GET' }, many = (n) => Array.from({ length: n }, () => ({ requestMethod: 'GET' }));
    const RULES = [undefined, null, 1, 'x', [], {}, { condition: {} }, { source: net }, { condition: {}, source: net }, { condition: { x: 1 }, source: net }, { condition: { requestMethod: 'GET' }, source: 'x' }, { condition: { requestMethod: 'GET' }, source: {} },
      { condition: { requestMethod: 'GET' }, source: { cacheName: 1 } }, { condition: { requestMethod: 'GET' }, source: null }, { condition: { urlPattern: '/([a-z]+)' }, source: net }, { condition: { urlPattern: '/(.*)' }, source: net }, { condition: { urlPattern: '/{' }, source: net },
      { condition: { urlPattern: {} }, source: net }, { condition: { urlPattern: new URLPattern({ pathname: '/x/:y' }) }, source: net }, { condition: { urlPattern: new URLPattern({ pathname: '/x/(\\\\\\\\d+)' }) }, source: net }, { condition: { urlPattern: { pathname: '/(a|b)' } }, source: net },
      { condition: { requestMethod: 'a b' }, source: net }, { condition: { requestMethod: 'TRACE' }, source: net }, { condition: { requestMethod: 'connect' }, source: net }, { condition: { requestMethod: '' }, source: net }, { condition: { requestMethod: 'get' }, source: net }, { condition: { requestMethod: 'X-own' }, source: net }, { condition: { requestMethod: '\\u0100' }, source: net },
      { condition: { requestMode: 'x' }, source: net }, { condition: { requestMode: 'navigate' }, source: net }, { condition: { requestDestination: 'x' }, source: net }, { condition: { requestDestination: '' }, source: net }, { condition: { runningStatus: 'x' }, source: net }, { condition: { runningStatus: 'running' }, source: net },
      { condition: { or: [] }, source: net }, { condition: { or: [{}] }, source: net }, { condition: { or: [{ requestMethod: 'GET' }], requestMethod: 'GET' }, source: net }, { condition: { or: [{ requestMethod: 'GET' }], not: { requestMethod: 'GET' } }, source: net }, { condition: { or: 1 }, source: net }, { condition: { _or: [] }, source: net },
      { condition: { not: {} }, source: net }, { condition: { not: { requestMethod: 'GET' }, requestMode: 'cors' }, source: net }, { condition: { not: { not: { requestMethod: 'GET' } } }, source: net },
      { condition: { requestMethod: 'GET' }, source: 'fetch-event' }, { condition: { requestMethod: 'GET' }, source: 'race-network-and-fetch-handler' }, { condition: { requestMethod: 'GET' }, source: 'cache' },
      [{ condition: { requestMethod: 'GET' }, source: net }, { condition: {}, source: net }]];
    const DEEP = [8, 9, 10, 11].map((n) => ({ condition: deep(n), source: net }));
    oninstall = (e) => { late = e;
      e.waitUntil((async () => {
        await keep('own', () => [InstallEvent.prototype.hasOwnProperty('addRoutes'), e.addRoutes.length, e.addRoutes.name, e.constructor.name].join());
        await keep('nothing', () => e.addRoutes());
        for (const [i, rule] of RULES.entries()) await keep(i, () => e.addRoutes(rule));
        for (const [i, rule] of DEEP.entries()) await keep('deep ' + i, () => e.addRoutes(rule));
        await keep('many', () => e.addRoutes({ condition: { or: many(5000) }, source: net }));
        await keep('one', () => e.addRoutes({ condition: { requestMethod: 'GET' }, source: net }));
        await keep('too many', () => e.addRoutes(Array(256).fill({ condition: { requestMethod: 'GET' }, source: net })));
        await keep('one that is none', () => e.addRoutes([{ condition: { requestMethod: 'GET' }, source: net }, { condition: {}, source: net }]));
        await keep('made', () => new InstallEvent('install').addRoutes({ condition: { requestMethod: 'GET' }, source: net }));
        await keep('other this', () => InstallEvent.prototype.addRoutes.call(self, []));
        const order = [], rule = { get source() { order.push('source'); return net; }, get condition() { order.push('condition'); return new Proxy({ requestMethod: 'GET' }, { get: (of, name) => { order.push(String(name)); return of[name]; } }); } };
        await keep('order', () => e.addRoutes(rule));
        said.push(order.join());
      })());
    };`,
  /* A worker that has no listener for a fetch. */
  'silent.js': `${NAMES}
    oninstall = (e) => e.waitUntil((async () => { for (const source of ['network', 'cache', 'fetch-event', 'race-network-and-fetch-handler', { cacheName: 'x' }]) await keep(source, () => e.addRoutes({ condition: { requestMethod: 'GET' }, source })); })());`,
  /* What a refused rule does to the install. */
  'refused.js': `oninstall = (e) => { e.addRoutes({ condition: {}, source: 'network' }).catch(() => {}); };`,
  'routes.js': `${NAMES}
    onactivate = (e) => e.waitUntil(clients.claim());
    onfetch = (e) => { const { pathname, search } = new URL(e.request.url), html = { headers: { 'content-type': 'text/html' } };
      if (pathname.endsWith('/pass')) return;
      if (pathname.startsWith('/race/') || pathname === '/f/race') {
        if (search === '?quick') e.respondWith(new Response('quick handler', html));
        else if (search === '?slow') e.respondWith(new Promise((r) => setTimeout(r, 1500)).then(() => new Response('slow handler', html)));
        else if (search === '?fails') e.respondWith(Response.error());
        else if (search === '?never') e.respondWith(new Promise(() => {}));
        else if (search.startsWith('?asks')) e.respondWith(fetch(search === '?asks' ? e.request : e.request.clone()).then(async (r) => new Response('asked: ' + await r.text())));
        return;
      }
      if (e.request.mode === 'navigate' && !pathname.startsWith('/f/')) return;
      if (pathname !== '/told') e.respondWith(new Response('handler ' + pathname, html)); };
    oninstall = (e) => e.waitUntil((async () => {
      await skipWaiting();
      const one = await caches.open('one'), two = await caches.open('two');
      for (const p of ['/cached', '/f/cached', '/named/other']) await one.put(p, new Response('one ' + p, { headers: { 'content-type': 'text/html' } }));
      for (const p of ['/cached', '/named']) await two.put(p, new Response('two ' + p));
      await one.put('/two', new Response('one')); await two.put('/two', new Response('two'));
      await one.put(new Request('/vary', { headers: { 'x-own': '1' } }), new Response('vary', { headers: { vary: 'x-own' } }));
      await one.put('/leads', Response.redirect('/none', 302));
      const far = new URL('/opaque', location).href.replace('//a.', '//b.');
      await one.put(far, await fetch(far, { mode: 'no-cors' }));
      const adds = (what, of) => keep(what, () => e.addRoutes(of)), at = (urlPattern, source) => ({ condition: { urlPattern }, source });
      await adds('first', at('/net/*', 'network'));
      await adds('rest', [at('/cached*', 'cache'), at('/uncached', 'cache'), at('/named', { cacheName: 'two' }), at('/named/other', { cacheName: 'two' }), at('/named/none', { cacheName: 'three' }), at('/handler/*', 'fetch-event'), at('/handler/x', 'network'),
        { condition: { urlPattern: '/both/*', not: undefined, requestMethod: 'GET', requestMode: 'cors' }, source: 'network' },
        { condition: { or: [{ urlPattern: '/either/1' }, { not: { or: [{ not: { urlPattern: '/other/*' } }] } }] }, source: 'network' },
        { condition: { urlPattern: '/method', requestMethod: 'post' }, source: 'network' }, { condition: { urlPattern: '/mode', requestMode: 'same-origin' }, source: 'network' }, { condition: { urlPattern: '/dest/*', requestDestination: 'image' }, source: 'network' },
        at('/query?a=1', 'network'), at('relative/*', 'network'), at({ pathname: '/init/*' }, 'network'), at({ hostname: 'b.localhost', pathname: '/cross' }, 'network'), at({ pathname: '/near' }, 'network'), at({ pathname: '/opaque', hostname: 'b.localhost' }, 'cache'), at('/moves', 'network'),
        { condition: { urlPattern: '/runs/*', runningStatus: 'running' }, source: 'network' }, { condition: { urlPattern: '/still/*', runningStatus: 'not-running' }, source: 'network' },
        at('/f/net', 'network'), at('/f/cached', 'cache'), at('/f/uncached', 'cache'), at('/f/handler', 'fetch-event'), at('/f/pass', 'fetch-event'), at('/f/race\\\\?*', 'race-network-and-fetch-handler'),
        ...['/two', '/vary', '/leads'].map((of) => at(of, 'cache')), ...['/h#x', '/sub/*', new URLPattern({ pathname: '/lower' }, { ignoreCase: true }), '/q?b', '/\u00e9', '/a%2Fb', '/u/:name', '/w/*', '/opt{ional}?', '/rep/:part+'].map((of) => at(of, 'network')), at('/race/*', 'race-network-and-fetch-handler')]);
    })());`,
};

const answers = (name, { url, res, req, text }) => {
  const own = { 'access-control-allow-origin': '*', 'cache-control': 'no-cache' };
  if (SCRIPTS[name]) return text('text/javascript', SCRIPTS[name]);
  const next = ORDER[ORDER.indexOf(name) + 1];
  if (PAGES[name]) return text('text/html', pageOf(name, PAGES[name], { helps: HELPS, next }));
  if (name === 'moves') { res.writeHead(302, { location: '/cached' }); return res.end(); }
  if (name === 'race/moves') { res.writeHead(302, { location: '/net/y' }); return res.end(); }
  if (name === 'race/missing') { res.writeHead(404); return res.end('missing'); }
  if (name === 'race/slow' || name === 'f/race' && url.search === '?quick') return setTimeout(() => text('text/html', 'slow server'), 1500);
  return text(name.endsWith('.js') ? 'text/javascript' : 'text/html', name.endsWith('.js') ? '1' : 'server ' + req.url, own);
};
const headers = ['sec-fetch-dest', 'sec-fetch-mode', 'sec-fetch-site', 'referer', 'origin', 'accept'];
/* The server's part of a race is given up where the worker answers at once, and may not have left by then. When a script is asked for again, by itself, is
   for `wire_service_workers_native`. */
const races = (of) => /race(\/slow)?\?(quick|fails)|missing\?pass|referer=\S+\.js/.test(of);
const { rows } = await pagesBeside(args, { name: 'routes', first: 'a', last: ORDER.at(-1), headers, answers, races }, 60);
report(rows);
