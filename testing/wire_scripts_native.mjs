// A page's module scripts and its dedicated workers against real Chrome's over HTTP/1.1. One loopback server serves a page that has modules
// import others, now and later, by the attributes and the headers that say how, that states a referrer policy in each way there is, and that
// makes workers one behind another: classic ones and modules, from its own origin, by a redirect, from a blob: and a data: address, and some
// that fail. Each imports a script, fetches and sends a synchronous XMLHttpRequest. Chrome loads it headed from a fresh profile, then
// apiclient-host --seed on the same port, and what each sent is compared, request by request with its fields in order, and what the page was
// told. Its classic scripts import modules too: inline ones, those from outside by each way to ask for one, and what a script evaluates.
//
//   node testing/wire_scripts_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_scripts_native.mjs', ['chrome', 'host']);

/* What each worker does. `base` stands before the addresses of one that has no address of its own to resolve them by. */
const SCRIPT = `(async () => {
const said = [], says = (...of) => said.push(of), base = self.base ?? "";
says("location", location.href.startsWith("blob:") ? "blob:" : location.href, location.origin, self.origin, self.name);
says("is", typeof window, typeof document, self instanceof DedicatedWorkerGlobalScope, isSecureContext, crossOriginIsolated);
try { importScripts(base + "imported.js?1", base + "imported.js?2"); says("imported", self.imported); } catch (e) { says("imported", e.name, e.message); }
try { importScripts(base + "nothing.js"); } catch (e) { says("not there", e.name); }
try {
  const xhr = new XMLHttpRequest();
  xhr.open("GET", base + "sync", false);
  xhr.send();
  says("sync", xhr.status, xhr.responseText);
} catch (e) { says("sync", e.name); }
try { const r = await fetch(base + "fetched", { headers: { a: "b" } }); says("fetched", r.type, r.status, await r.text()); } catch (e) { says("fetched", e.name); }
try { const r = await fetch(base + "posted", { method: "POST", body: "x" }); says("posted", r.status); } catch (e) { says("posted", e.name); }
postMessage(said);
})()`;

/* The same of a module, which imports one of its own origin and one of another before that, and one more behind it. */
const module = (own, other) => `import "${own}dependency.js?static"; import "${other}dependency.js?static";
${SCRIPT.replace('postMessage(said);', `try { await import("${own}dependency.js?later"); says("imports later"); } catch (e) { says("imports later", e.name); } postMessage(said);`)}`;

const PAGE = `<!doctype html><body><script>(async () => {
const said = [], script = ${JSON.stringify(SCRIPT)}, module = ${JSON.stringify(module('OWN', 'OTHER'))};
const works = (name, url, init) => new Promise(done => {
  const worker = new Worker(url, init);
  const ends = (...of) => { said.push([name, ...of]); worker.terminate(); done(); };
  worker.onmessage = e => ends(...e.data);
  worker.onerror = e => { e.preventDefault(); ends(e.type, e instanceof ErrorEvent, e.message); };
});
const adds = (src, attributes) => new Promise(done => {
  const script = Object.assign(document.createElement("script"), { type: "module", src });
  for (const name in attributes) script.setAttribute(name, attributes[name]);
  window.imported = (...of) => { said.push([src, of]); done(); };
  script.onerror = () => { said.push([src, "error"]); done(); };
  document.body.append(script);
});
await adds("/dir/script.js?plain", {});
await adds("/dir/script.js?with", { crossorigin: "use-credentials" });
await adds("/dir/script.js?anonymous", { crossorigin: "anonymous" });
await adds("/dir/script.js?states&policy=no-referrer", {});
await adds("/dir/script.js?states&policy=unsafe-url", {});
await adds("/dir/script.js?attribute", { referrerpolicy: "no-referrer" });
await adds("/dir/script.js?both&policy=unsafe-url", { referrerpolicy: "no-referrer" });
await adds("/moves?to=/dir/script.js?moved", {});
await adds("http://127.0.0.1:" + location.port + "/dir/script.js?other", {});
await adds("http://127.0.0.1:" + location.port + "/dir/script.js?other,with", { crossorigin: "use-credentials" });
const classic = (name, src, attributes) => new Promise(done => {
  const script = document.createElement("script");
  for (const name in attributes) script.setAttribute(name, attributes[name]);
  window.imported = (...of) => { said.push([name, of]); done(); };
  if (src.startsWith("import")) script.text = src; else script.src = src;
  document.body.append(script);
});
const away = "http://127.0.0.1:" + location.port + "/dir/classic.js?";
await classic("inline", "import('./dependency.js?inline').then(() => imported('came'), imported)", {});
await classic("own", "/moves?to=/dir/classic.js?own", {});
await classic("states a policy", "/dir/classic.js?policy=no-referrer", {});
await classic("has a policy", "/dir/classic.js?attribute", { referrerpolicy: "no-referrer" });
await classic("from another", "/moves?to=" + away + "muted", {});
await classic("from another with CORS", away + "cors", { crossorigin: "" });
await classic("from another with credentials", away + "with", { crossorigin: "use-credentials" });
await classic("evaluates", "/dir/evaluates.js", {});
const texts = async (name, does) => { await new Promise(done => { window.imported = (...of) => { said.push([name, of]); done(); }; does(); }); };
const imports = what => "import('./dependency.js?" + what + "').then(() => imported('came'))";
await texts("a timer", () => { setTimeout(imports("timer")); });
await texts("a handler's attribute", () => { const b = document.createElement("b"); b.setAttribute("onclick", imports("handler")); b.click(); });
await texts("a javascript: address", () => { location.href = "javascript:void " + imports("javascript"); });
/* It imports while a module of its address is on its way. */
window.isRun = () => document.body.append(Object.assign(document.createElement("script"), { type: "module", src: "/dir/twice.js" }));
await classic("of one address", "/dir/twice.js", { crossorigin: "" });
const other = "http://127.0.0.1:" + location.port, own = location.origin + "/", base = "self.base = '" + own + "';";
await works("own", "/dir/worker.js?own", { name: "a name" });
await works("own again", "/dir/worker.js?own");
await works("states a policy", "/dir/worker.js?policy=unsafe-url");
await works("states another", "/dir/worker.js?policy=no-referrer");
await works("moved", "/moves?to=/dir/worker.js?moved");
await works("moved away", "/moves?to=" + other + "/dir/worker.js?away");
await works("not there", "/nothing.js");
await works("a page", "/dir/page.html");
await works("throws", "/dir/throws.js");
await works("blob", URL.createObjectURL(new Blob([base + script])));
await works("data", "data:text/javascript," + encodeURIComponent(base + script));
await works("module", "/dir/module.js", { type: "module" });
await works("module without credentials", "/dir/module.js?omit", { type: "module", credentials: "omit" });
await works("module that states a policy", "/dir/module.js?policy=no-referrer", { type: "module" });
await works("module, moved", "/moves?to=/dir/module.js?moved", { type: "module" });
await works("module of a blob", URL.createObjectURL(new Blob([base + module.replaceAll("OWN", own).replaceAll("OTHER", other + "/")], { type: "text/javascript" })), { type: "module" });
await works("module of data", "data:text/javascript," + encodeURIComponent(base + module.replace("OWN", other + "/").replaceAll("OWN", own).replaceAll("OTHER", other + "/")), { type: "module" });
try { new Worker(other + "/dir/worker.js?other"); } catch (e) { said.push(["another's", e.name]); }
const states = content => document.head.append(Object.assign(document.createElement("meta"), { name: "referrer", content }));
const asks = async name => {
  await fetch("/asked?" + name);
  await fetch(other + "/asked?" + name, { mode: "no-cors" });
  await adds("/dir/script.js?" + name, {});
};
await fetch("/asked?init", { referrerPolicy: "no-referrer" });
await fetch("/asked?init,more", { referrerPolicy: "unsafe-url" });
await fetch(other + "/asked?init,more", { referrerPolicy: "unsafe-url", mode: "no-cors" });
await fetch("/asked?none", { referrer: "" });
await fetch(new Request("/asked?request", { referrerPolicy: "same-origin" }));
await fetch(new Request(new Request("/asked?request,anew", { referrerPolicy: "no-referrer" }), { cache: "no-store" }));
for (const word of ["always", "no-such-word", "NEVER", " origin ", "origin-when-crossorigin", "same-origin"]) { states(word); await asks(encodeURIComponent(word)); }
await fetch("/end", { method: "POST", body: JSON.stringify(said) });
})()</script>`;

let run = null, asked = [];
const server = createServer((req, res) => {
  const { pathname, searchParams } = new URL(req.url, 'http://localhost');
  if (pathname === '/favicon.ico') { res.writeHead(404); return res.end(); }
  if (pathname === '/page/of') { res.writeHead(200, { 'content-type': 'text/html', 'set-cookie': 'c=1', 'referrer-policy': 'origin' }); return res.end(PAGE); }
  if (pathname === '/end') {
    let body = '';
    req.on('data', (d) => { body += d; });
    return req.on('end', () => { run = JSON.parse(body); res.end(); });
  }
  const fields = [];
  for (let i = 0; i < req.rawHeaders.length; i += 2) fields.push(`${req.rawHeaders[i]}: ${req.rawHeaders[i + 1]}`);
  asked.push([`${req.method} ${req.url}`, ...fields]);
  const head = { 'cache-control': 'no-store', 'content-type': 'text/javascript' };
  if (pathname === '/moves') { res.writeHead(302, { ...head, location: req.url.slice('/moves?to='.length) }); return res.end(); }
  if (searchParams.has('policy')) head['referrer-policy'] = searchParams.get('policy');
  if (pathname === '/dir/worker.js') { res.writeHead(200, head); return res.end(SCRIPT); }
  const cors = { ...head, 'access-control-allow-origin': req.headers.origin ?? '*', 'access-control-allow-credentials': 'true' };
  if (pathname === '/dir/script.js') {
    res.writeHead(200, cors);
    const of = new URL(req.url, 'http://localhost').search;
    return res.end(`import "./dependency.js${of}"; import "http://localhost:${server.address().port}/dir/deeper.js${of}";
await import("./dependency.js${of}&later").then(() => imported(import.meta.url), e => imported(e.name));`);
  }
  const imports = (what) => `import('./dependency.js?${what}').then(() => imported('came'), (e) => imported(e.message))`;
  if (pathname === '/dir/classic.js') {
    res.writeHead(200, cors);
    return res.end(`import('http://localhost:${server.address().port}/dependency.js${new URL(req.url, 'http://localhost').search}').then(() => ${imports('relative')});`);
  }
  if (pathname === '/dir/evaluates.js') {
    res.writeHead(200, cors);
    return res.end(`eval("import('./dependency.js?eval')").then(() => (0, eval)("import('./dependency.js?indirect')")).then(() => new Function("${imports('function')}")());`);
  }
  if (pathname === '/dir/twice.js') {
    const isFirst = asked.filter(([what]) => what === `GET ${req.url}`).length === 1;
    const script = isFirst ? `isRun(); setTimeout(() => ${imports('twice')}, 100);` : 'export {};';
    return setTimeout(() => { res.writeHead(200, cors); res.end(script); }, isFirst ? 0 : 700);
  }
  if (pathname === '/dir/module.js') { res.writeHead(200, head); return res.end(module('./', `http://127.0.0.1:${server.address().port}/dir/`)); }
  if (pathname.endsWith('/deeper.js')) { res.writeHead(200, cors); return res.end(`import "./dependency.js?of${req.url}";`); }
  if (pathname.endsWith('/dependency.js')) { res.writeHead(200, cors); return res.end('export {};'); }
  if (pathname === '/dir/throws.js') { res.writeHead(200, head); return res.end('throw new Error("a");'); }
  if (pathname === '/dir/page.html') { res.writeHead(200, { ...head, 'content-type': 'text/html' }); return res.end('postMessage(["it ran"]);'); }
  if (pathname.endsWith('/imported.js')) { res.writeHead(200, head); return res.end('self.imported = (self.imported ?? 0) + 1;'); }
  if (pathname.endsWith('/nothing.js')) { res.writeHead(404, head); return res.end(); }
  res.writeHead(200, { ...head, 'content-type': 'text/plain' });
  res.end(pathname);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://localhost:${server.address().port}/page/of?this`;
const ended = () => run !== null;
const all = () => [...asked.map((of) => ['sent', ...of]), ...(run ?? []).flatMap(([name, ...of]) => of.map((said) => [name, said]))];
const c = launchChrome(args.chrome, seed, ['--no-proxy-server']);
for (const until = Date.now() + 40000; !ended() && Date.now() < until;) await new Promise((r) => setTimeout(r, 200));
const chrome = all(), isThere = ended();
await c.stop();
[run, asked] = [null, []];
let host = null;
const last = await hostSession(args, seed, { done: () => { if (ended()) host ??= all(); return ended(); }, ms: 40000 });
host ??= all();
server.close();

const rows = [["Chrome reached the page's end", isThere, `${chrome.length} things`]];
for (let i = 0; i < Math.max(chrome.length, host.length); i++) {
  const [want, got] = [chrome[i], host[i]].map((of) => JSON.stringify(of ?? 'nothing'));
  rows.push([(chrome[i] ?? host[i]).slice(0, 2).join(' ').slice(0, 80), want === got, want === got ? want.slice(0, 160) : `Chrome ${want}, host ${got}`]);
}
report(rows, last);
