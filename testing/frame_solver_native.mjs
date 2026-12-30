// The document of a frame of another site is solved as any other, under its own origin: apiclient-host --seed runs a loopback page with one,
// which has a request behind a question about its address and a sink that its fragment reaches. The two post to each other all the time. Of the
// request and the sink the solver of that document says a record and a finding, that of the page has a record of what the page asks for once the frame posted
// something to it, and the server is asked what the visit does, once, and nothing else.
//
//   node testing/frame_solver_native.mjs --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('frame_solver_native.mjs', ['host']);
const INNER = `<!doctype html><title>inner</title><body><p id=at></p><script>onmessage = (e) => { document.title = e.data.n; parent.postMessage(e.data, "*"); };
parent.postMessage({ token: "t7" }, "*");
(async () => {
  const me = await (await fetch('/api/me')).json();
  if (new URLSearchParams(location.search).get('admin') === 'yes') fetch('/forced/of/' + me.id, { method: 'POST', body: 'a=1' });
  at.innerHTML = decodeURIComponent(location.hash.slice(1));
})();</script>`;
/* It stands beside the first in the renderers of its origin. */
const SECOND = `<!doctype html><title>second</title><script>setTimeout(() => { localStorage.setItem("of", "second"); document.cookie = "of=second"; }, 200);</script>`;
const PAGE = (port) => `<!doctype html><title>page</title><p>text</p><iframe src="http://b.test:${port}/inner?x=1"></iframe><iframe src="http://b.test:${port}/second"></iframe><script>
  let n = 0;
  setInterval(() => frames[0].postMessage({ n: ++n }, "*"), 100);
  onmessage = (e) => { if (e.data.token && location.search.includes("more")) fetch("/orders/" + e.data.token, { method: "POST" }); };
</script>`;

const asked = [];
const server = createServer((req, res) => {
  asked.push(`${req.method} ${req.headers.host.split(':')[0]}${req.url}`);
  const [type, text] = { '/': ['text/html', PAGE(server.address().port)], '/inner?x=1': ['text/html', INNER], '/second': ['text/html', SECOND], '/api/me': ['application/json', '{"id":7}'] }[req.url] ?? ['text/plain', ''];
  res.writeHead(200, { 'content-type': type, 'cache-control': 'no-store' });
  res.end(text);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const { port } = server.address(), inner = `http://b.test:${port}/`;
const records = new Set(), told = new Set(), found = [];
const session = await hostSession(args, `http://a.test:${port}/`, {
  solves: true,
  done: () => found.length > 0 && told.size > 0 && [...records].some((of) => of.includes('/forced/')),
  ms: 60000,
  line: (name, of) => {
    if (name === '@RECORD' && of.url.startsWith(inner)) records.add(`${of.method} ${of.address}`);
    if (name === '@RECORD' && of.address.includes('/orders/')) told.add(`${of.url} ${of.method} ${of.address}`);
    if (name === '@FOUND') found.push(of);
  },
});
server.close();

const visit = ['GET a.test/', 'GET b.test/api/me', 'GET b.test/inner?x=1', 'GET b.test/second'], all = asked.filter((of) => !of.endsWith('/favicon.ico')).sort();
report([
  ['the request behind a question of the frame has a record', [...records].some((of) => /^POST .*\/forced\/of\//.test(of)), [...records].join('; ') || 'nothing'],
  ['the page has a record of what it asks for once the frame gave it a word', [...told].some((of) => of.startsWith('http://a.test') && of.endsWith('/orders/t7')), [...told].join('; ') || 'nothing'],
  ['the sink in the frame has a finding of its own document', found.some((of) => of.url.startsWith(inner)), found.map((of) => `${of.url} ${of.poc}`).join('; ') || 'nothing'],
  ['the server was asked what the visit does, once', JSON.stringify(all) === JSON.stringify(visit), all.join(', ')],
], session);
