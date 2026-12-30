// What a page and its frame of another site say to each other behind a click that nobody made: apiclient-host --seed runs a loopback page whose button asks the
// frame for a token, and whose order goes with that. The solver of each document has its half, and what they say goes from one to the other
// by the zone. The page has a record of the order, the frame one of what it notes, and the server is asked what the visit does and nothing else.
//
//   node testing/talk_native.mjs --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('talk_native.mjs', ['host']);
const FRAME = `<!doctype html><title>frame</title><script>let count = 0;
onmessage = (e) => {
  if (e.data.ask === 'token') e.source.postMessage({ token: 't' + ++count }, e.origin);
  if (e.data.done) fetch('/notes/' + e.data.done, { method: 'POST' });
};</script>`;
const PAGE = (port) => `<!doctype html><title>page</title><button id=b>buy</button><iframe src="http://b.test:${port}/frame"></iframe><script>
  b.onclick = () => frames[0].postMessage({ ask: 'token' }, 'http://b.test:${port}');
  onmessage = (e) => {
    if (e.origin !== 'http://b.test:${port}') return;
    fetch('/orders/' + e.data.token, { method: 'POST' });
    e.source.postMessage({ done: e.data.token }, '*');
  };
</script>`;

const asked = [];
const server = createServer((req, res) => {
  asked.push(`${req.method} ${req.headers.host.split(':')[0]}${req.url}`);
  res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store' });
  res.end({ '/': PAGE(server.address().port), '/frame': FRAME }[req.url] ?? '');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const { port } = server.address();
const WANTED = [`http://a.test:${port}/ POST http://a.test:${port}/orders/t1`, `http://b.test:${port}/frame POST http://b.test:${port}/notes/t1`];
const records = new Set();
const session = await hostSession(args, `http://a.test:${port}/`, {
  solves: true,
  done: () => WANTED.every((of) => records.has(of)),
  ms: 60000,
  line: (name, of) => {
    if (name === '@RECORD') records.add(`${of.url} ${of.method} ${of.address}`);
  },
});
server.close();

const all = asked.filter((of) => !of.endsWith('/favicon.ico')).sort();
const said = [...records].join('; ') || 'nothing';
report([
  ['the page has a record of the order that goes with the word of the frame', records.has(WANTED[0]), said],
  ['the frame has one of what it notes once the page answered', records.has(WANTED[1]), said],
  ['the server was asked what the visit does', JSON.stringify(all) === JSON.stringify(['GET a.test/', 'GET b.test/frame']), all.join(', ')],
], session);
