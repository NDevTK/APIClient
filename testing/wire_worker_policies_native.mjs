// The policies of workers: which script a document with a Cross-Origin-Embedder-Policy may have a worker of, whether that is isolated, and what it may ask
// other origins for and with which cookies, by its own policy and not by that of who made it (HTML §7.1.4 and §10.2.4), for each kind of worker beside
// Chrome's.
//
//   node testing/wire_worker_policies_native.mjs --host <apiclient-host> --chrome <Chrome's binary>
"use strict";
import { hostArguments, report } from './host_session.mjs';
import { pageOf, pagesBeside } from './pages_beside.mjs';

const args = hostArguments('wire_worker_policies_native.mjs', ['host', 'chrome']);

const POLICIES = ['none', 'require-corp', 'credentialless'];
/* What a worker says of itself, to whoever `to` is. */
const WORKER = `const other = location.origin.replace('//a.', '//b.');
const isOwn = location.search.slice(1);
const shot = async (path, options) => { try { return (await fetch(other + path + '?by=' + isOwn, options)).type; } catch (e) { return e.name; } };
const says = async () => [self.crossOriginIsolated, typeof SharedArrayBuffer, await shot('/plain', { mode: 'no-cors' }), await shot('/corp', { mode: 'no-cors' }), await shot('/cors', { credentials: 'include' }), await shot('/plain', { mode: 'no-cors', credentials: 'include' })];`;
const SCRIPTS = {
  dedicated: `${WORKER} says().then((of) => postMessage(of));`,
  shared: `${WORKER} onconnect = (e) => says().then((of) => e.ports[0].postMessage(of));`,
  service: `${WORKER} oninstall = () => skipWaiting(); onactivate = (e) => e.waitUntil(clients.claim()); onmessage = (e) => e.waitUntil(says().then((of) => e.source.postMessage(of)));
    onfetch = (e) => { const { pathname, search } = new URL(e.request.url); if (pathname === '/by') e.respondWith(fetch(other + search.slice(1), { mode: 'no-cors' })); };`,
};
const HELPS = `const first = (of, on) => new Promise((r) => { of[on] = (e) => r(e); });
const dedicated = async (own) => { const w = new Worker('/w/dedicated?' + own); const said = await Promise.race([first(w, 'onmessage'), first(w, 'onerror')]); w.terminate(); return said.data ?? said.type; };
const shared = async (own) => { const w = new SharedWorker('/w/shared?' + own, document.title); const said = await Promise.race([first(w.port, 'onmessage'), first(w, 'onerror')]); return said.data ?? said.type; };
const c = navigator.serviceWorker;
const service = async (own) => {
  const r = await c.register('/w/service?' + own, { scope: '/' }).catch((e) => e);
  if (!r.scope) return r.name;
  const w = r.installing ?? r.waiting ?? r.active;
  if (w.state !== 'activated') await new Promise((d) => { w.onstatechange = () => w.state === 'activated' && d(); });
  while (c.controller !== w) await wait(20);
  w.postMessage(1);
  const said = (await first(c, 'onmessage')).data;
  /* What the worker gives a document with a policy of its own. */
  for (const path of ['/plain', '/corp']) said.push(path + ' ' + await fetch('/by?' + path, { mode: 'no-cors' }).then((r) => r.type, (e) => e.name));
  return said;
};`;
const page = (policy) => `document.cookie = 'own=1';
  say('is', crossOriginIsolated);
  for (const [kind, make] of [['dedicated', dedicated], ['shared', shared], ['service', service]]) for (const own of ${JSON.stringify(POLICIES)}) say(kind, own, JSON.stringify(await make(own)));
  await wait(200);
  for (const r of await c.getRegistrations()) await r.unregister();`;

const embedder = (policy) => (policy === 'none' ? {} : { 'cross-origin-embedder-policy': policy });
const answers = (name, { url, req, text }) => {
  if (POLICIES.includes(name)) {
    const next = POLICIES[POLICIES.indexOf(name) + 1];
    return text('text/html', pageOf(name, page(name), { helps: HELPS, next }), { ...embedder(name), 'cross-origin-opener-policy': 'same-origin' });
  }
  if (name.startsWith('w/')) return text('text/javascript', SCRIPTS[name.slice(2)], { ...embedder(url.search.slice(1)), 'service-worker-allowed': '/' });
  // The icon of the page's own site comes at any time.
  if (name === 'favicon.ico') return text('text/plain', 'x');
  const cookie = { 'set-cookie': 'their=1; SameSite=None; Secure' };
  if (name === 'corp') return text('text/plain', 'x', { ...cookie, 'cross-origin-resource-policy': 'cross-origin' });
  if (name === 'cors') return text('text/plain', 'x', { ...cookie, 'access-control-allow-origin': req.headers.origin ?? '*', 'access-control-allow-credentials': 'true' });
  return text('text/plain', 'x', cookie);
};
const headers = ['sec-fetch-dest', 'sec-fetch-mode', 'sec-fetch-site', 'referer', 'origin', 'cookie'];
const { rows } = await pagesBeside(args, { name: 'worker-policies', first: POLICIES[0], last: POLICIES.at(-1), headers, answers }, 20);
report(rows);
