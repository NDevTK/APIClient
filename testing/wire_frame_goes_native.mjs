// Where the documents of a page's frames go, against real Chrome's over HTTP/1.1. One loopback server serves a page by the name localhost with frames
// of 127.0.0.1. Each goes somewhere once it is loaded: by its own script, a link or a form, by the page around it, or it tries to have another
// window go. Each document that comes says itself to the server where it stands and who sent it. Chrome loads the page headed from a fresh
// profile, then apiclient-host --seed on the same port, and what is compared is what each document said and the fields of each request.
//
//   node testing/wire_frame_goes_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_frame_goes_native.mjs', ['chrome', 'host']);

/* What a document says as it is there: PORT stands for the server's. */
const TELLS = `const port = "PORT", own = new URL(document.currentScript.src).searchParams.get("name");
const says = (what) => { new Image().src = "http://localhost:" + port + "/said?" + encodeURIComponent(JSON.stringify(what).replaceAll(port, "P")); };
addEventListener("hashchange", () => says(["hash of " + own, location.hash]));
addEventListener("load", () => says([own, location.href.slice(0, 60).replace("#offered", ""), origin, document.referrer, name, parent === self, top[0] !== undefined, history.length > 0, document.cookie.split("; ").sort().join()]));`;
/* What each frame does, by its name, once it was loaded for a moment. */
const DOES = {
  itself: 'location = "/went?itself"',
  replaces: 'location.replace("/went?replaces")',
  link: 'const a = document.createElement("a"); a.href = "/went?link"; a.rel = "noreferrer"; document.body.append(a); a.click()',
  form: 'const f = document.createElement("form"); f.method = "post"; f.action = "/went?form"; f.innerHTML = "<input name=a value=b>"; document.body.append(f); f.submit()',
  near: 'location = "http://localhost:PORT/went?near"',
  moves: 'location = "/moves?http://localhost:PORT/moves?http://127.0.0.1:PORT/went?moves"',
  data: 'location = "data:text/html,<script src=http://127.0.0.1:PORT/tells.js?name=went_data></" + "script>"',
  blank: 'location = "about:blank"; setTimeout(() => says(["blank stays"]), 300)',
  reload: 'if (!sessionStorage.again) { sessionStorage.again = 1; location.reload(); }',
  steals: 'top.location = "/went?stolen"',
  leads: 'top.frames.led.location = "/went?led"',
  forbidden: 'try { top.frames.own.location.replace("/went?forbidden") } catch (e) { says(["replace", e.name, e.message]); } top.frames.own.location = "/went?forbidden"',
  forbidden_name: 'open("/went?forbidden_name", "own")',
  steals_name: 'open("/went?stolen_name", "_top")',
  offers: 'top.location = "http://localhost:PORT/#offered"',
  names: 'open("/went?named", "sibling")',
  mine: 'location = "/went?mine"',
  sibling: '',
  led: '',
  outer: '',
  linked: '',
  moved: '',
  empty: 'location = "/went?empty&status=204"',
  hashed: '',
  /* Those of a sandbox, whose words BOXES has. */
  box_top: 'top.location = "http://localhost:PORT/#box"',
  box_offers: 'top.location = "http://localhost:PORT/#offered"',
  box_touched: 'top.location = "http://localhost:PORT/#box"',
  box_leads: 'open("/went?box", "led"); top.frames.led.location.replace("/went?box")',
  hash: 'location.hash = "x"; setTimeout(() => says(["hash", location.hash, history.length > 0]), 300)',
};
const BOXES = { box_top: 'allow-scripts', box_offers: 'allow-scripts allow-top-navigation', box_touched: 'allow-scripts allow-top-navigation-by-user-activation', box_leads: 'allow-scripts allow-same-origin' };
/* The script before the frames has a server of theirs set its cookies, so each frame's request has them. */
const PAGE = `<!doctype html><title>goes</title><body><script src="http://127.0.0.1:PORT/sets.js"></script>
${Object.keys(DOES).filter((of) => of !== 'near' && of !== 'mine').map((of) => `<iframe name=${of} ${BOXES[of] ? `sandbox="${BOXES[of]}"` : ''} src="http://127.0.0.1:PORT/frame?${of}"></iframe>`).join('\n')}
<iframe name=near src="http://127.0.0.1:PORT/frame?near"></iframe><iframe name=own src="/frame?own"></iframe><iframe name=mine src="/frame?mine"></iframe><iframe name=ours src="/frame?ours"></iframe><iframe name=opened sandbox="allow-same-origin" src="/frame?opened"></iframe>
<script src="/tells.js?name=page"></script><script>
let loads = {};
for (const f of document.querySelectorAll("iframe")) f.onload = () => { loads[f.name] = (loads[f.name] ?? 0) + 1; };
addEventListener("load", () => setTimeout(() => {
  frames.ours.location = "/went?ours";
  frames.moved.location = "http://127.0.0.1:PORT/went?by_page";
  document.body.insertAdjacentHTML("beforeend", "<a rel=noreferrer target=linked href=http://127.0.0.1:PORT/went?by_link></a>");
  document.body.lastChild.click();
  document.getElementsByName("opened")[0].sandbox = "allow-scripts";
  frames.opened.location.reload();
  frames.hashed.location = "http://127.0.0.1:PORT/frame?hashed#x";
}, 1500));
/* The server answers this when nothing came to it for a while. */
addEventListener("load", () => setTimeout(async () => {
  await fetch("/quiet");
  let near; try { near = frames.near.document.title; } catch (e) { near = e.name; }
  says(["the page", near, JSON.stringify(Object.entries(loads).sort()), location.hash]);
}, 1600));
</script>`;

const FIELDS = /^(host|referer|origin|cookie|sec-fetch-.*|content-type|cache-control):/i;
let said = [], asked = [], port, lastCame = 0;
const filled = (text) => text.replaceAll('PORT', port);
const server = createServer((req, res) => {
  const url = new URL(req.url, 'http://x');
  if (url.pathname === '/quiet') {
    const looks = setInterval(() => { if (Date.now() - lastCame > 3000) { clearInterval(looks); res.end(); } }, 100);
    return undefined;
  }
  lastCame = Date.now();
  if (url.pathname === '/favicon.ico') { res.writeHead(404); return res.end(); }
  if (url.pathname === '/said') { said.push(JSON.parse(decodeURIComponent(url.search.slice(1)))); res.writeHead(404); return res.end(); }
  if (url.pathname === '/tells.js') { res.writeHead(200, { 'content-type': 'text/javascript' }); return res.end(filled(TELLS)); }
  const who = req.headers.host.startsWith('localhost') ? 'top' : 'other';
  const cookies = { 'cache-control': 'no-store', 'set-cookie': [`lax_${who}=1`, `strict_${who}=1; SameSite=Strict`, `none_${who}=1; SameSite=None; Secure`] };
  if (url.pathname === '/sets.js') { res.writeHead(200, { ...cookies, 'content-type': 'text/javascript' }); return res.end(); }
  const body = [];
  req.on('data', (of) => body.push(of)).on('end', () => {
    const fields = [];
    for (let i = 0; i < req.rawHeaders.length; i += 2) fields.push(`${req.rawHeaders[i]}: ${req.rawHeaders[i + 1]}`);
    for (const of of [`body: ${Buffer.concat(body)}`, ...fields.filter((of) => FIELDS.test(of))]) asked.push([`${req.method} ${req.url}`, of].map((of) => of.replaceAll(port, 'P')));
    const head = { ...cookies, 'content-type': 'text/html' };
    if (url.pathname === '/') { res.writeHead(200, head); return res.end(filled(PAGE)); }
    if (url.pathname === '/moves') { res.writeHead(302, { location: req.url.slice('/moves?'.length) }); return res.end(); }
    const status = Number(url.searchParams.get('status') ?? 200), name = [...url.searchParams.keys()][0];
    res.writeHead(status, head);
    if (status === 204) return res.end();
    const inner = name === 'outer' ? '<iframe src="http://localhost:PORT/frame?inner"></iframe>' : '';
    const does = name === 'own' || name === 'ours' ? '' : name === 'inner' ? 'open("/went?by_inner", "_parent")' : name === 'opened' ? 'says(["opened", origin])' : DOES[name] ?? '';
    const is = url.pathname === '/frame' && does !== '';
    res.end(filled(`<!doctype html><title>${name}</title><body><script src="/tells.js?name=${url.pathname.slice(1)}_${name}"></script>${inner}${is ? `<script>addEventListener("load", () => setTimeout(() => { try { ${does} } catch (e) { says([own, e.name, e.message]); } }, 700))</script>` : ''}`));
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = String(server.address().port);
const seed = `http://localhost:${port}/`;
const ended = () => said.some(([who]) => who === 'the page');
const all = () => [...said.map((of) => [`says ${of[0]}`, ...of.slice(1)]), ...asked.map(([of, field]) => [of, ...field.split(/: (.*)/)])].toSorted();
const c = launchChrome(args.chrome, seed, ['--no-proxy-server']);
for (const until = Date.now() + 25000; !ended() && Date.now() < until;) await new Promise((r) => setTimeout(r, 200));
const chrome = all(), isThere = ended();
await c.stop();
[said, asked] = [[], []];
let host = null;
const last = await hostSession(args, seed, { done: () => { if (ended()) host ??= all(); return ended(); }, ms: 40000 });
host ??= all();
server.close();

const rows = [['the page of Chrome said something', isThere, `${chrome.length} things`]];
const key = (of) => JSON.stringify(of.slice(0, 2)), has = (list, of) => list.filter((one) => key(one) === key(of));
for (const of of new Map([...chrome, ...host].map((one) => [key(one), one])).values()) {
  const [want, got] = [chrome, host].map((list) => JSON.stringify(has(list, of)));
  rows.push([of.slice(0, 2).join(' ').slice(0, 90), want === got, want === got ? want.slice(0, 200) : `Chrome ${want}, host ${got}`]);
}
report(rows, last);
