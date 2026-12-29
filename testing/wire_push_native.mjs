// Push and notifications of a site whose person said nothing: what a page and its service worker read of them and are refused, beside Chrome, and what the
// solver finds behind a push and behind a click on what is shown for it, which neither browser has.
//
//   node testing/wire_push_native.mjs --host <apiclient-host> --chrome <Chrome's binary>
"use strict";
import { hostArguments, report } from './host_session.mjs';
import { pageOf, pagesBeside } from './pages_beside.mjs';

const args = hostArguments('wire_push_native.mjs', ['host', 'chrome']);
const KEY = 'BEl62iUYgUivxIkv69yViEuiBIa-Ib9-SkvMeAtA3LFgDzkrxZJjSgSnfckjBJuBkr3qBUYIHBQFLXYp5Nksh8U';

/* `tries` is what a step gives or throws; `BOTH` are steps that a page and a worker take. */
const HELPS = `const KEY = '${KEY}', key = (applicationServerKey, userVisibleOnly = true) => ({ applicationServerKey, userVisibleOnly });
const kinds = (...names) => names.map((name) => name + ' ' + typeof self[name]).join(', ');
const shows = (v) => v && typeof v === 'object' ? Object.prototype.toString.call(v) + ' ' + JSON.stringify(v) : String(v);
const tries = async (what, does) => { try { return what + ': ' + shows(await does()); } catch (e) { return what + ' throws ' + e.name + ': ' + e.message; } };
const both = async (r) => { const p = r.pushManager, all = []; const t = async (...of) => all.push(await tries(...of));
  all.push(kinds('PushManager', 'PushSubscription', 'PushSubscriptionOptions', 'PushMessageData', 'PushEvent', 'NotificationEvent', 'PushSubscriptionChangeEvent', 'Notification'));
  await t('same', () => [r.pushManager === p, PushManager.supportedContentEncodings === PushManager.supportedContentEncodings, Object.isFrozen(PushManager.supportedContentEncodings), PushManager.supportedContentEncodings]);
  await t('has none', () => p.getSubscription()); await t('state', () => p.permissionState({ userVisibleOnly: true })); await t('state unseen', () => p.permissionState());
  await t('query', async () => (await navigator.permissions.query({ name: 'push', userVisibleOnly: true })).state); await t('query notifications', async () => (await navigator.permissions.query({ name: 'notifications' })).state);
  await t('query unseen', () => navigator.permissions.query({ name: 'push' }));
  for (const [name, of] of Object.entries({ none: undefined, null: key(null), short: key('x'), marks: key('!!!'), empty: key(''), padded: key(KEY + '='), number: key(new TextEncoder().encode('1234567890')), three: key(new Uint8Array(3)), zeros: key(new Uint8Array(65)), text: key(KEY), unseen: key(KEY, false), wrong: 5 })) await t('subscribe ' + name, () => p.subscribe(of));
  await t('show', () => r.showNotification('T', { body: 'b' })); await t('show nothing', () => r.showNotification()); await t('show wrong', () => r.showNotification('T', { silent: true, vibrate: 1 })); await t('shown', () => r.getNotifications()); await t('of a tag', () => r.getNotifications({ tag: 'x' }));
  await t('max', () => Notification.maxActions); await t('asks', () => typeof Notification.requestPermission); await t('PushManager', () => new PushManager()); return all; };`;

const EVENTS = `const events = async () => { const all = []; const t = async (...of) => all.push(await tries(...of)); const data = (data) => new PushEvent('push', { data }).data;
  await t('no type', () => new PushEvent()); await t('no data', () => new PushEvent('push').data); await t('undefined', () => data(undefined)); await t('null', () => data(null).text()); await t('number', () => data(5).json());
  await t('text', () => [data('h\\u00e9').text(), data('h\\u00e9').arrayBuffer().byteLength, data('h\\u00e9').bytes().join(), data('h\\u00e9').blob().size, data('h\\u00e9').blob().type]); await t('lone', () => data('\\ud800').bytes().join());
  await t('buffer', () => data(new Uint8Array([123, 125])).json()); await t('no json', () => data('x').json()); await t('mark', () => data(new Uint8Array([239, 187, 191, 49])).text()); await t('its kind', () => data('x')); await t('is a new one', () => { const bytes = new Uint8Array([49]), of = data(bytes); bytes[0] = 50; return [of.text(), of.bytes() === of.bytes()]; });
  await t('notified', () => new NotificationEvent('x')); await t('of none', () => new NotificationEvent('x', {})); await t('of another', () => new NotificationEvent('x', { notification: {} })); await t('changed', () => { const e = new PushSubscriptionChangeEvent('x'); return [e.oldSubscription, e.newSubscription, e.bubbles, e instanceof ExtendableEvent]; });
  await t('waits', () => new PushEvent('push').waitUntil(1)); await t('made here', () => new Notification('x')); await t('handlers', () => ['push', 'pushsubscriptionchange', 'notificationclick', 'notificationclose'].map((of) => self['on' + of])); return all; };`;

/* The last four lines hear what no server and no person of the test does. That its script is asked for again, some time behind the page, is a race with the
   end of the browser. */
const WORKER = `${HELPS} ${EVENTS} oninstall = () => skipWaiting(); onactivate = (e) => e.waitUntil(clients.claim());
onmessage = async (e) => { const { source } = e; source.postMessage([await tries('state', () => Notification.permission), ...await both(registration), ...await events()]); };
onpush = (e) => { const of = e.data.json(); if (of.kind === 'news') e.waitUntil(registration.showNotification(of.title, { data: { at: '/hidden/news/' + of.id } }).then(() => fetch('/hidden/pushed', { method: 'POST', body: of.id }))); };
onnotificationclick = (e) => { if (e.action === 'mute') return fetch('/hidden/muted'); e.waitUntil(clients.openWindow(e.notification.data.at)); };
onpushsubscriptionchange = (e) => e.waitUntil(registration.pushManager.subscribe(key(KEY)).then((now) => fetch('/hidden/changed', { method: 'POST', body: JSON.stringify(now) })));`;

const pages = {
  a: `const c = navigator.serviceWorker; await c.register('/sw.js'); const r = await c.ready; if (!c.controller) await new Promise((d) => { c.oncontrollerchange = d; });
say('state', Notification.permission, 'pushManager' in window); const heard = new Promise((d) => { c.onmessage = ({ data }) => d(data); }); c.controller.postMessage(''); for (const line of await heard) say('worker', line);
const same = document.body.appendChild(document.createElement('iframe')); const says = new Promise((d) => { onmessage = ({ data }) => d(data); }); same.src = '/frame'; say('a frame of its own', await says);
// The first question of a page has the answer of a person who is not there, which differs: nothing asks for the state behind it.
for (const line of await both(r)) say('page', line);
const n = new Notification('x', { body: 'b', actions: [] }); say('not shown', await new Promise((d) => { n.onerror = (e) => d(e.type); n.onshow = (e) => d(e.type); }), n.title, n.body, n.close());
const other = document.body.appendChild(document.createElement('iframe')); const tells = new Promise((d) => { onmessage = ({ data }) => d(data); }); other.src = at('b', '/frame'); say('a frame of another origin', await tells);`,
};
const FRAME = `<script>(async () => { const all = [Notification.permission, (await navigator.permissions.query({ name: 'notifications' })).state, (await navigator.permissions.query({ name: 'push', userVisibleOnly: true })).state]; if (all[0] === 'denied') all.push(await Notification.requestPermission(), await new Promise((r) => Notification.requestPermission(r))); parent.postMessage(all.join(), '*'); })()</script>`;
const answers = (name, { text }) => {
  if (name === 'sw.js') return text('text/javascript', WORKER);
  if (name === 'frame') return text('text/html', FRAME);
  return text('text/html', pages[name] ? pageOf(name, pages[name], { helps: HELPS }) : '');
};
const { rows, records } = await pagesBeside(args, { name: 'push', first: 'a', last: 'a', headers: [], answers, solves: '/hidden/news/', races: (of) => of.includes('/sw.js') }, 60);
for (const of of ['pushed', 'muted', 'news/', 'changed']) rows.push([`the solver has /hidden/${of}`, records.some(({ address }) => address.includes(`/hidden/${of}`)), `${records.length} records`]);
report(rows);
