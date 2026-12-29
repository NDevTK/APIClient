// A person changes one value of a request that the page signs, and the page's own code makes the request again. The server takes a request only with
// the right signature over its body, a time of the last minute and the token of the cookie: so what was changed by hand is refused, and what the
// page made again goes through. The page never asks for it, since the server says that this person is no admin.
//
//   node testing/window_composes_native.mjs --host <apiclient-host> [--picture <file.ppm>]
"use strict";
import { createHmac, randomBytes } from 'node:crypto';
import { createServer } from 'node:http';
import { hostArguments } from './host_session.mjs';
import { BLUE, FIELD, nap, panelWindow, until } from './panel_window.mjs';
import { TOP, type } from './window_places.mjs';

const args = hostArguments('window_composes_native.mjs', ['host'], ' [--picture <file.ppm>]');
const PAGE = `<!doctype html><title>Till</title><h1>Till</h1><input id=amount><script>
const hex = (bytes) => [...new Uint8Array(bytes)].map((of) => of.toString(16).padStart(2, '0')).join('');
async function pay() {
  if (!amount.value) return;
  const body = JSON.stringify({ amount: amount.value, currency: 'EUR', at: Date.now() }), code = new TextEncoder();
  const key = await crypto.subtle.importKey('raw', code.encode('s3cret'), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  const signature = hex(await crypto.subtle.sign('HMAC', key, code.encode(body)));
  return fetch('/api/pay', { method: 'POST', headers: { 'content-type': 'application/json', 'x-signature': signature, 'x-xsrf-token': /xsrf=([^;]*)/.exec(document.cookie)[1] }, body });
}
fetch('/api/me').then((reply) => reply.json()).then((me) => { if (me.admin) { const button = document.createElement('button'); button.onclick = pay; document.body.append(button); } });
</script>`;
const heard = [], tokens = [];
const server = createServer((req, res) => {
  let body = '';
  req.on('data', (part) => { body += part; }).on('end', () => {
    const answer = (status, of) => { res.writeHead(status, { 'content-type': 'application/json' }); res.end(JSON.stringify(of)); };
    if (req.url === '/') {
      tokens.push(randomBytes(8).toString('hex'));
      res.writeHead(200, { 'content-type': 'text/html', 'set-cookie': `xsrf=${tokens.at(-1)}; Path=/` });
      return res.end(PAGE);
    }
    if (req.url !== '/api/pay') return answer(200, { admin: false });
    const says = JSON.parse(body), signed = createHmac('sha256', 's3cret').update(body).digest('hex');
    const wrong = [
      req.headers['x-signature'] !== signed && 'signature',
      Math.abs(Date.now() - says.at) > 60000 && 'time',
      (req.headers['x-xsrf-token'] !== tokens.at(-1) || req.headers.cookie !== `xsrf=${tokens.at(-1)}`) && 'token',
    ].filter(Boolean);
    heard.push({ amount: says.amount, wrong });
    answer(wrong.length ? 403 : 200, { wrong });
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const { put, click, places, isBare, first, text, shows, close } = panelWindow(args.host, `http://127.0.0.1:${server.address().port}/`);
const rows = [];
const holds = (name, is, said = '') => { rows.push(!!is); console.log(`  ${is ? 'PASS' : 'FAIL'} ${name}${is ? '' : ` (${said || 'it does not'})`}`); };
holds('the solver has the request that the page did not make', await until(() => /@RECORD [^\n]*\/api\/pay/.test(text()), 60000));
// Nobody clicks on what is not there yet.
await until(async () => !await isBare([780, TOP + 10, 1000, TOP + 32]));
click([890, TOP + 20]);
/* The page's own request stands first, by itself at times: the one that is meant is the second. */
const SECOND = [780, TOP + 220, 1380, TOP + 520];
holds('the list has both requests', await until(async () => !await isBare(SECOND)));
click([950, TOP + 66]);
put(...type('/api/pay'));
holds('the filter leaves the one with this address', await until(async () => await isBare(SECOND) && !await isBare([780, TOP + 130, 1380, TOP + 170])));
click([950, TOP + 151]);
const button = [762, TOP + 100, 1384, TOP + 145];
const opens = await first(BLUE, 20, button);
holds('its detail can be sent', opens);
if (opens) click(opens);
else console.log(await shows());
// The headers, and then the body: its amount is the first of that.
let seen = [];
const fields = await until(async () => { seen = await places(FIELD, 8); return seen.length >= 6 && seen; });
holds('the form has a field for each value', fields, `${JSON.stringify(seen)}, and the button that is meant first is at ${JSON.stringify(await first(BLUE, 20, button))}, pressed at ${JSON.stringify(opens)}`);
if (opens && !fields) console.log(await shows());
if (fields) {
  click(fields[3]);
  put('key End End 35', ...Array(8).fill('key Backspace Backspace 8'), ...type('25'), 'key Enter Enter 13');
}
await nap(1000);
if (args.picture) put(`picture ${args.picture}`);
/** Sends what the form has, over the window's question. What the server heard. */
async function sends(at) {
  if (!at) return null;
  const [x, y] = at, before = heard.length;
  click([x, y]);
  const confirms = await first(BLUE, 40, [200, 300, 1200, 800]);
  // What is pressed as the question comes up is not meant for it.
  await nap(1500);
  if (confirms) click(confirms);
  return until(() => heard[before]);
}
const composes = await first(BLUE, 20, button);
holds('Compose is meant first once a value is another', composes?.[0] > 805, JSON.stringify(composes));
const byHand = await sends(composes && [composes[0] + 70, composes[1]]);
holds('the server refuses what was changed by hand', byHand?.amount === '25' && byHand.wrong.includes('signature'), JSON.stringify(byHand));
const again = await first(BLUE, 20, button);
if (again) click(again);
await nap(3000);
if (args.picture) put(`picture ${args.picture}.2`);
const made = await sends(await first(BLUE, 20, button));
holds('the server takes what the page made again', made?.amount === '25' && !made.wrong.length, JSON.stringify(made));
if (args.picture) { await nap(1000); put(`picture ${args.picture}.3`); await nap(300); }
const crash = await close();
server.close(); server.closeAllConnections();
if (crash) console.log(`  FAIL ${crash}`);
console.log(`${rows.filter(Boolean).length} of ${rows.length} hold`);
process.exit(rows.every(Boolean) && !crash ? 0 : 1);
