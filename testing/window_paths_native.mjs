// The windows and the frames that only a path of the solver makes: apiclient-host --seed runs a loopback page whose buttons nobody clicks. One opens a sign-in in a
// window that tells its opener a token, and the page then sends it. One makes a frame whose script sends a form. A link opens a screen without an opener,
// and one button a window that its opener policy keeps apart. Of what each asks for the solver says a record, and the server is asked for their documents, once each,
// and for nothing that has another method than GET. A frame of another origin is recorded and not asked for.
//
//   node testing/window_paths_native.mjs --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('window_paths_native.mjs', ['host']);
const page = (title, script) => `<!doctype html><title>${title}</title><body><script>${script}</script>`;
const send = (to) => `fetch('/api/${to}', { method: 'POST', body: 'a=1' })`;
const PAGE = (port) => `<!doctype html><title>page</title><body><button id=sign>Sign in</button><button id=frames>Frame</button><button id=far>Far</button><button id=kept>Kept</button>
<a id=next href="/next" target="_blank">Next</a><script>
  let w; sign.onclick = () => { w = open("/sign-in", "sign", "width=400"); };
  onmessage = (e) => { if (w && e.source === w && e.origin === origin) { fetch("/api/orders/" + e.data.token, { method: "POST" }); } };
  const frame = (src) => { const f = document.createElement("iframe"); f.src = src; document.body.append(f); };
  frames.onclick = () => frame("/screen"); far.onclick = () => frame("http://b.test:${port}/checkout");
  kept.onclick = () => { const k = open("/kept"); setTimeout(() => { if (k.closed) ${send('closed')}; }, 500); };
</script>`;
const SERVED = {
  '/sign-in': page('sign in', 'opener.postMessage({ token: "t7" }, origin); close();'),
  '/screen': `<!doctype html><title>screen</title><form action="/api/form" method=post><input name=plan value=pro></form><script>${send('screen')}; document.forms[0].submit();</script>`,
  '/next': page('next', `if (opener === null) ${send('next')};`),
  '/kept': page('kept', `if (opener === null) ${send('kept')};`),
};
const asked = [];
const server = createServer((req, res) => {
  asked.push(`${req.method} ${req.headers.host.split(':')[0]}${req.url}`);
  const text = req.url === '/' ? PAGE(server.address().port) : SERVED[req.url];
  res.writeHead(text ? 200 : 404, { 'content-type': 'text/html', ...(req.url === '/kept' ? { 'cross-origin-opener-policy': 'same-origin' } : {}) });
  res.end(text ?? '');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const { port } = server.address();
const WANTED = ['orders/t7', 'form', 'screen', 'next', 'kept', 'closed'].map((of) => `POST /api/${of}`);
const records = new Set();
/* Chrome heeds such a policy of a secure context alone, as localhost is one. */
const session = await hostSession(args, `http://a.localhost:${port}/`, {
  solves: true,
  done: () => WANTED.every((of) => records.has(of)),
  ms: 60000,
  line: (name, of) => {
    if (name === '@RECORD') records.add(`${of.method} ${of.address.replace(`http://a.localhost:${port}`, '')}`);
  },
});
server.close();

const all = asked.filter((of) => !of.endsWith('/favicon.ico')).sort();
report([
  ...WANTED.map((of) => [`a record has ${of}`, records.has(of), [...records].join('; ') || 'nothing']),
  ['the server was asked for each document once, and for nothing else', JSON.stringify(all) === JSON.stringify(['GET a.localhost/', ...Object.keys(SERVED).map((of) => `GET a.localhost${of}`)].sort()), all.join(', ')],
], session);
