// A site that the person isolated, against what others begin: a page of it that says what is in its address, and each way by which another site would
// have it do so. None gets there but where the site itself led the window out before. Each row is there with the site isolated and without, and the
// second one is the control: there the same act does reach it. Four names of one loopback server are the sites, and apiclient-host has windows without a
// screen.
//
//   node testing/window_isolated_native.mjs --host <apiclient-host> [--only <words of a row>]
"use strict";
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { BACK, RELOAD, TOP, MIDDLE, click, command, go as goes } from './window_places.mjs';

const args = hostArguments('window_isolated_native.mjs', ['host'], ' [--only <words of a row>]');

/* What each document has. `at` is the address of a site; `later` waits. */
const COMMON = `const at = (name, to) => 'http://' + name + '.localhost:' + location.port + to;
  const says = (...of) => fetch('/told?' + encodeURIComponent(of.join(' ')));
  const later = (ms) => new Promise((r) => setTimeout(r, ms)), its = new URLSearchParams(location.search), of = its.get('c');
  const posts = (to, target = '') => { const form = document.createElement('form'); form.method = 'post'; form.action = to; form.target = target; document.documentElement.append(form); form.submit(); };`;

/* A page of the site that is to be isolated: it says what is in its address, and what others tell it. */
const BANK = `const name = of ?? location.pathname.slice(1);
  addEventListener('message', (e) => says('heard', e.data));
  says('ran', name, document.cookie || 'signed out', opener ? 'with an opener' : 'alone');
  if (of && opener) try { opener.postMessage('back of ' + of, '*'); } catch {}
  const ACTS = { popup: () => open(at('sign-in', its.get('to')), 'pop'), script: () => { location = at('sign-in', its.get('to')); }, form: () => posts(at('sign-in', its.get('to'))),
    posts: () => { open('about:blank', 'pop'); posts(at('sign-in', its.get('to')), 'pop'); }, redirector: () => { location = '/url?q=' + encodeURIComponent(at('sign-in', its.get('to'))); } };
  const worker = navigator.serviceWorker, all = new BroadcastChannel('all');
  if (location.pathname === '/own/page') (async () => {
    await worker.register('/own.js', { scope: '/own/' });
    while (!worker.controller) await later(20);
    addEventListener('message', (e) => { if (e.ports[0]) worker.controller.postMessage('take', [e.ports[0]]); });
    says('own', of, await (await fetch('/own/x')).text());
  })();
  if (location.pathname === '/meets') {
    all.onmessage = (e) => says(self === top ? 'its page' : 'its frame', 'hears', e.data);
    const shared = new SharedWorker('/shared.js?' + its.get('w')); shared.port.onmessage = (e) => says(self === top ? 'its page' : 'its frame', 'is', e.data);
  }
  if (location.pathname === '/calls') setTimeout(() => all.postMessage(of), 300);
  onkeydown = (e) => { if (e.key === 'a') ACTS[its.get('does')](); };`;
const OWN = `const says = (...of) => fetch('/told?' + encodeURIComponent(of.join(' ')));
  onfetch = (e) => { if (new URL(e.request.url).pathname === '/own/x') e.respondWith(new Response('mine')); };
  onmessage = (e) => { e.ports[0].onmessage = (e) => says('its worker hears', e.data); e.ports[0].postMessage('the worker'); };
  onactivate = (e) => e.waitUntil(clients.claim());`;
const SHARED = `let n = 0; onconnect = (e) => e.ports[0].postMessage('number ' + ++n);`;

/* The other sites: evil, and one that signs in. What a page does by itself is in its address, and by a key in \`ACTS\`. */
const OTHER = `const bank = (c, more = '') => at('bank', '/in?c=' + c + more), run = its.get('run'), key = its.get('key');
  const ACTS = {
    get: () => { location = bank(of); }, post: () => posts(bank(of)), gets: () => { const f = document.createElement('form'); f.action = at('bank', '/in'); f.innerHTML = '<input name=c value=' + of + '>'; document.documentElement.append(f); f.submit(); },
    twice: async () => { location = at('bank', '/none'); await later(400); location = bank(of); },
    signs: () => { location = at('sign-in', '/?run=get&c=' + of); }, opens: () => { open(bank(of)); }, alone: () => { open(bank(of), '', 'noopener'); }, back: () => history.back(),
    frame: () => { const f = document.createElement('iframe'); f.src = bank(of); document.documentElement.append(f); },
    image: () => { new Image().src = bank(of); }, fetch: () => { fetch(bank(of), { mode: 'no-cors', credentials: 'include' }).catch(() => says('failed', of)); },
    code: () => { const s = document.createElement('script'); s.src = bank(of); document.documentElement.append(s); }, beacon: () => navigator.sendBeacon(bank(of)),
    socket: () => { new WebSocket(bank(of).replace('http', 'ws')); }, style: () => { const l = document.createElement('link'); l.rel = 'stylesheet'; l.href = bank(of); document.documentElement.append(l); },
    leads: () => { opener.location = bank(of); }, tells: () => { opener.postMessage('from ' + of, '*'); },
    ad: () => { const f = document.createElement('iframe'); f.src = at('evil', '/?run=inside&c=' + of); document.documentElement.append(f); },
    inside: () => { parent.opener.postMessage('from ' + of, '*'); top.location = bank(of); },
    holds: async () => { const w = open(bank(of)); while ((await (await fetch('/has')).text()) !== 'yes') await later(50); await later(300);
      const length = w.length, was = w.closed; try { w.postMessage('from ' + of, '*'); w.location = bank('steered'); } catch {} says('holds', of, was, length); },
  };
  const worker = navigator.serviceWorker, asks = (does) => worker.controller.postMessage({ does, c: of });
  Object.assign(ACTS, {
    works: async () => { await worker.register('/sw.js', { scope: '/w/' }); await (await worker.ready).navigationPreload.enable(); while (!worker.controller) await later(20); says('works'); },
    behind: () => { asks('fetch'); location = at('sign-in', '/'); }, gives: () => fetch('/w/gives?c=' + of), goes: () => asks('navigate'),
    framed: () => { const f = document.createElement('iframe'); f.src = '/w/leads?c=' + of; document.documentElement.append(f); },
    meets: () => { const f = document.createElement('iframe'); f.src = at('bank', '/meets?c=' + of + '&w=' + its.get('w')); document.documentElement.append(f); },
    port: () => { const w = open(at('bank', '/own/page?c=port')); onmessage = async () => { await later(600); const { port1, port2 } = new MessageChannel(); w.postMessage('take', '*', [port2]);
      port1.onmessage = (e) => says('evil hears', e.data); setInterval(() => port1.postMessage('evil'), 100); }; },
  });
  if (run) ACTS[run](); else says('stands', of ?? '');
  onkeydown = (e) => { if (e.key === 'a') ACTS[key](); };`;

/* The worker of evil: it has the site be asked behind its pages, in what it answers them, and where it leads them. */
const WORKER = `const at = (name, to) => 'http://' + name + '.localhost:' + location.port + to, bank = (c) => at('bank', '/in?c=' + c), later = (ms) => new Promise((r) => setTimeout(r, ms));
  const asks = (c) => fetch(bank(c), { mode: 'no-cors', credentials: 'include' }).then(() => new Response('it came'), () => new Response('nothing'));
  onactivate = (e) => e.waitUntil(clients.claim());
  onfetch = (e) => { const url = new URL(e.request.url), c = url.searchParams.get('c');
    if (url.pathname === '/w/leads') e.respondWith(Response.redirect(bank(c)));
    if (url.pathname === '/w/gives') e.respondWith(asks(c));
    if (url.pathname === '/w/ahead') e.respondWith(e.preloadResponse); };
  onmessage = (e) => { const { does, c } = e.data; e.waitUntil(does === 'fetch' ? later(300).then(() => asks(c)) : e.source.navigate(bank(c)).catch(() => 0)); };`;

const link = (to, more = '') => `<a href="${to}" ${more} style="position:absolute;left:0;top:0;width:300px;height:100px;background:#0f0"></a>`;
/* Not so soon behind the press before that it is a second click. */
const go = (address) => ['wait 600', ...goes(address)];
const A = 'key a KeyA 65 a', LINK = click(150, TOP + 50), WAIT = 'wait 700';

let port = 0, isHome = false;
const { origin, step, holds, told, startsAgain, ends } = await scripted(args.host, (pathname, res) => {
  const { host, cookie } = res.req.headers, url = new URL(res.req.url, `http://${host}`), of = url.searchParams.get('c'), name = host.split('.localhost')[0];
  const page = (script, body = '', more = {}) => res.writeHead(200, { 'content-type': 'text/html', ...more }).end(`<!doctype html>${body}<script>${COMMON}${script}</script>`);
  const sends = (to) => res.writeHead(302, { location: to }).end();
  const to = (site, rest) => `http://${site}.localhost:${port}${rest}`;
  const code = { '/own.js': OWN, '/shared.js': SHARED, '/sw.js': WORKER }[pathname];
  if (code) return res.writeHead(200, { 'content-type': 'text/javascript' }).end(code);
  if (name.endsWith('bank')) {
    if (!['/favicon.ico', '/told'].includes(pathname)) told().push(`asked ${of ?? pathname} ${res.req.method}${cookie ? '' : ' without a cookie'}`);
    if (['/', '/home'].includes(pathname)) isHome = true;
    if (pathname === '/none') return res.writeHead(204).end();
    if (pathname === '/login') return sends(to('sign-in', url.searchParams.get('to')));
    if (pathname === '/url') return sends(url.searchParams.get('q'));
    return page(BANK, pathname === '/link' ? link(url.searchParams.get('to'), url.searchParams.get('more') ?? '') : '', { 'set-cookie': 'signed=in; SameSite=Lax' });
  }
  if (of === 'held') isHome = false;
  if (pathname === '/has') return res.writeHead(200, { 'cache-control': 'no-store' }).end(isHome ? 'yes' : 'no');
  if (['/redirect', '/w/ahead'].includes(pathname)) return sends(to('bank', `/in?c=${of}`));
  if (pathname === '/meta') return page('', `<meta http-equiv=refresh content="0;url=${to('bank', `/in?c=${of}`)}">`);
  return page(OTHER, pathname === '/link' ? link(to('bank', `/in?c=${of}`)) : '');
}, [], { isSeeded: false, size: [1000, 700] });
port = new URL(origin).port;
const at = (site, rest) => `http://${site}.localhost:${port}${rest}`;

async function table(isOn) {
  const word = isOn ? 'isolated' : 'not isolated', begun = told().length, since = () => told().slice(begun);

  /* One act that would have the site run \`c\`. \`acts\` follow the first page, once it says that it stands. */
  async function row(what, c, first, acts, { gets = !isOn, also = [], runs = true, method = 'GET', starts = null } = {}) {
    if (args.only && !what.includes(args.only)) return;
    const ran = told().length;
    for (const [site, rest, says] of first) await step(`${word}: ${what}, ${site}`, ['key Escape Escape 27', ...go(at(site, rest))], says ? [says] : []);
    await starts?.();
    await step(`${word}: ${what}`, [...acts, WAIT, `says ${c}`], [`[window] @SAYS ${c}`, ...(gets ? also : [])]);
    const own = told().slice(ran).filter((of) => of.split(' ')[1] === c && /^(asked|ran) /.test(of)), found = own.map((of) => of.split(' ')[0]);
    holds(`${word}: ${what}: it ${gets ? 'is' : 'is not'} there`, gets ? found.includes('asked') && (!runs || found.includes('ran') && own.some((of) => of.startsWith(`asked ${c} ${method}`))) : !own.length, own.join('; '));
  }
  const closes = async () => { if (!args.only) await step(`${word}: it closes`, command('key w KeyW 87'), []); };
  const evil = (c, how) => ['evil', `/?c=${c}&${how}`, `stands ${c}`];


  for (const [what, key, method] of [['a script', 'get'], ['a form', 'gets'], ['a form that posts', 'post', 'POST'], ['a window', 'opens'], ['a window that knows nothing of it', 'alone']]) await row(what, `by-${key}`, [evil(`by-${key}`, `key=${key}`)], [A], { method });
  await row('a link', 'link', [['evil', '/link?c=link', 'stands link']], LINK);
  await row('a link with Ctrl', 'control', [['evil', '/link?c=control', 'stands control']], [...command(...LINK), 'key Escape Escape 27'], { runs: false });
  await row('the middle button', 'middle', [['evil', '/link?c=middle', 'stands middle']], [`move 150 ${TOP + 50}`, 'press auxiliary', 'release auxiliary'], { runs: false });
  await row('a refresh', 'meta', [], go(at('evil', '/meta?c=meta')));
  await row('a redirect of an address that the person wrote', 'typed', [], go(at('evil', '/redirect?c=typed')));
  await row('a frame', 'frame', [evil('frame', 'key=frame')], [A]);
  for (const key of ['image', 'fetch', 'code', 'beacon', 'socket', 'style']) await row(`a request: ${key}`, key, [evil(key, `key=${key}`)], [A], { runs: false });

  /* What evil has a service worker do. */
  if (!args.only || args.only.includes('worker')) await step(`${word}: evil has a worker`, go(at('evil', '/w/?run=works')), ['works']);
  const page = (c, key) => ['evil', `/w/?c=${c}&key=${key}`, `stands ${c}`];
  await row('a worker behind its page', 'behind-its-page', [page('behind-its-page', 'behind')], [A], { runs: false });
  await row('a worker in what it answers', 'answer', [page('answer', 'gives')], [A], { runs: false });
  await row('a redirect of a worker', 'worker-leads', [], go(at('evil', '/w/leads?c=worker-leads')));
  await row('a frame that a worker redirects', 'worker-frame', [page('worker-frame', 'framed')], [A]);
  await row('a worker that has its page go', 'worker-goes', [page('worker-goes', 'goes')], [A]);
  await row('a redirect of what is asked for ahead of a worker', 'ahead', [], go(at('evil', '/w/ahead?c=ahead')));

  /* The worker of the site itself, and what its documents under another's page share with its own. */
  if (!args.only) {
    await step(`${word}: the site has its own worker`, go(at('bank', '/own/page?c=its')), ['own its mine']);
    await step(`${word}: a page of the site and a frame of it at evil`, ['key Escape Escape 27', ...go(at('bank', `/meets?w=${isOn}`)), 'wait 500', ...command('key t KeyT 84'), 'wait 300', ...go(at('evil', `/?c=framed&run=meets&w=${isOn}`))],
      ['its page is number 1', ...(isOn ? [] : ['its frame is number 1'])], ['its frame is number 2', ...(isOn ? ['its frame is number 1'] : [])]);
    await step(`${word}: they hear no word of each other`, [...command('key t KeyT 84'), 'wait 300', ...go(at('bank', '/calls?c=all')), WAIT], ['its page hears all'], ['its frame hears all']);
    await closes();
    await closes();
  }

  await row('the way back by a script', 'past', [['bank', '/in?c=before', 'ran before signed=in alone'], evil('past', 'key=back')], [A], { gets: false });
  holds(`${word}: the way back by a script led there`, args.only || (since().filter((of) => of.startsWith('ran before')).length === 2) === !isOn);

  await row('the site itself, by another origin of it', 'own', [['www.bank', `/link?to=${encodeURIComponent(at('bank', '/in?c=own'))}`, 'ran link signed=in alone']], LINK, { gets: true });

  /* Out by an act of the site, and back in. */
  for (const begins of ['redirect', 'script', 'form', 'popup', 'posts', 'redirector']) {
    for (const run of ['get', 'post']) {
      const c = `${begins}-${run}`, isPopup = ['popup', 'posts'].includes(begins), to = encodeURIComponent(`/?run=${run}&c=${c}`);
      const does = begins === 'redirect' ? [[], go(at('bank', `/login?to=${to}`))] : [[['bank', `/out?does=${begins}&to=${to}`, 'ran out signed=in alone']], [A]];
      await row(`out by a ${begins}, back by ${run}`, c, ...does, {
        gets: true, method: run.toUpperCase(), also: [`ran ${c} signed=in ${isPopup ? 'with an opener' : 'alone'}`, ...(isPopup ? [`heard back of ${c}`] : [])] });
      if (isPopup) await closes();
    }
  }
  await row('what came back is loaded again', 'again', [], go(at('bank', `/login?to=${encodeURIComponent('/?run=get&c=again')}`)), { gets: true });
  if (!args.only) await step(`${word}: by the person`, [WAIT, ...RELOAD], ['asked again GET', 'ran again signed=in alone']);

  /* `gets` is what a site that is isolated has of it. */
  const out = (does, rest) => ['bank', `/out?does=${does}&to=${encodeURIComponent(rest)}`, 'ran out signed=in alone'];
  await row('a popup comes back more than once', 'often', [out('popup', '/?run=twice&c=often')], [A], { gets: true, also: ['ran often signed=in with an opener', 'heard back of often'] });
  await closes();
  await row('its own tab comes back once', 'second', [out('script', '/?run=twice&c=second')], [A]);
  if (!args.only) await step(`${word}: a popup sends its opener a message`, [...go(at('bank', out('popup', '/?run=tells&c=message')[1])), 'wait 900', A], ['heard from message']);
  await closes();
  await row('a popup has its opener go', 'led', [out('popup', '/?run=leads&c=led')], [A]);
  await closes();
  if (!args.only) await step(`${word}: a frame in a popup sends the opener a message`, [...go(at('bank', out('popup', '/?run=ad&c=ad')[1])), 'wait 900', A, WAIT, 'says ad'], ['[window] @SAYS ad', ...(isOn ? [] : ['heard from ad'])], isOn ? ['heard from ad', 'asked ad GET'] : []);
  await closes();
  const by_link = (c, more = '', way = (to) => to) => ['bank', `/link?to=${encodeURIComponent(way(at('sign-in', `/?run=get&c=${c}`)))}&more=${encodeURIComponent(more)}`, 'ran link signed=in alone'];
  await row('out by a link of the site, and back', 'clicked', [by_link('clicked')], LINK);
  await row('out by a link of the site to a window with an opener, and back', 'beside', [by_link('beside', 'target=pop rel=opener')], LINK);
  await closes();
  await row('out by a link to a redirect of the site that names the other one, and back', 'named', [by_link('named', '', (to) => `/url?q=${encodeURIComponent(to)}`)], LINK);
  await row('a stranger opens the one that signs in, and it leads to the site', 'returns', [evil('returns', 'key=signs')], [A]);
  await row('back past where the site led out', 'behind', [evil('behind', 'key=get'), ['bank', `/login?to=${encodeURIComponent('/?c=stay')}`, 'stands stay']], [...BACK, WAIT, A]);
  await row('another program', 'program', [], [], { starts: () => startsAgain('--seed', at('bank', '/in?c=program')) });

  /* The person goes on to the first page, and who opened the window has no hold on it. */
  const on = isOn ? ['key Tab Tab 9', 'key Enter Enter 13'] : go(at('bank', '/home'));
  await step(`${word}: a stranger holds the window`, ['key Escape Escape 27', ...go(at('evil', '/?c=held&key=holds'))], ['stands held']);
  await step(`${word}: the person goes to the first page`, [A, 'wait 900', ...on], [isOn ? 'ran  signed=in alone' : 'ran home signed=in with an opener', `holds held ${isOn} 0`], isOn ? ['asked held GET', 'asked steered GET', 'heard from held'] : []);
  await step(`${word}: it closes`, command('key w KeyW 87'), []);
  holds(`${word}: the window behind it ${isOn ? 'is as good as closed' : 'is reached'}`, since().includes('asked steered GET') === !isOn);
}

await step('the first page of the site', [...go(at('bank', '/'))], ['ran  signed=in alone']);
await table(false);
/* What a stranger opened there before is gone once the site is isolated, and so is what its worker had of others. */
const HEARS = 'its worker hears evil';
await step('a stranger has a way to the worker of the site', ['key Escape Escape 27', ...go(at('evil', '/?c=port&key=port')), WAIT, A], ['own port mine', HEARS, 'evil hears the worker']);
await step('the site is isolated', [...click(134, 58), 'wait 900', 'key \\s Space 32 \\s', 'wait 300', 'key Enter Enter 13', WAIT, WAIT, 'says parted'], ['ran  signed=in alone', '[window] @SAYS parted']);
await step('and its worker hears nobody', ['wait 500', 'says quiet'], ['[window] @SAYS quiet'], [HEARS]);
await step('but serves the site', go(at('bank', '/own/page?c=since')), ['own since mine']);
await step('it is isolated no more', [...click(134, 58), 'wait 900', 'key \\s Space 32 \\s', 'wait 300', 'key Enter Enter 13', WAIT, 'says free'], ['[window] @SAYS free']);
await step('the window closes', command('key w KeyW 87'), []);
await step('a stranger opens the site, which is isolated then', ['key Escape Escape 27', ...go(at('evil', '/?c=late&run=get'))], ['ran late signed=in alone']);
await step('and it begins anew at its first page', [...click(134, MIDDLE), 'wait 900', 'key \\s Space 32 \\s', 'wait 300', 'key Enter Enter 13', WAIT, 'says anew'], ['ran  signed=in alone', '[window] @SAYS anew'], ['ran late signed=in alone']);
await table(true);
await ends();
