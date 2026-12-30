import { createServer } from 'node:http';

const { nap, panelWindow, until } = await import('./panel_window.mjs'); const { TOP, click, go, type, ADDRESS } = await import('./window_places.mjs');
const [host, mode='between', count='40', slow='0'] = process.argv.slice(2);
const heard = [];
const server = createServer((req, res) => { heard.push(`${req.url} ${req.headers.authorization ? Buffer.from(req.headers.authorization.slice(6),'base64') : '-'}`);
  const say = () => { if (req.url.startsWith('/other/')) { res.writeHead(401, { 'WWW-Authenticate': 'Basic realm="r"' }); return res.end('none'); } res.writeHead(200, { 'Content-Type': 'text/html' });
  res.end(req.url.startsWith('/sends') ? `<body style="margin:0;background:#00c800"><script>onclick = () => { const r = new XMLHttpRequest(); r.open('GET', '/other/x'); r.onload = () => fetch('/had' + r.status); r.send(); };</script>` : 'open'); };
  req.url.startsWith('/other/') ? setTimeout(say, Number(slow)) : say(); });
await new Promise((r) => server.listen(0, '127.0.0.1', r)); const port = server.address().port;
const { put, text, close } = panelWindow(host, `http://127.0.0.1:${port}/`, ['--disable-solver']);
await until(() => heard.length); await nap(1000);
for (let i = 0; i < Number(count); i++) {
  put(...go(`127.0.0.1:${port}/sends${i}`)); await until(() => heard.some((h) => h.startsWith(`/sends${i} `))); await nap(500);
  const n = heard.length, d = i * 37 % 1100, address = `127.0.0.1:${port}/open${i}`, acts = [...click(420, 62), ...type(address), 'key Enter Enter 13'];
  put(...click(700, TOP + 600));
  // the click, then so long, then the keys with a gap among them
  if (mode === 'between') { const k = 3 + (i * 5) % (acts.length - 4); put(...acts.slice(0, k), `wait ${d}`, ...acts.slice(k)); } else put(`wait ${d}`, ...acts);
  const at = Date.now(); const ok = await until(() => heard.some((h) => h.startsWith(`/open${i} `)), 5000);
  if (!ok || Date.now() - at > d + 1500 || heard.slice(n).some((h) => !/^\/(other|open)/.test(h)) || process.env.ALL) console.log(i, d, ok ? 'ok' : 'LOST', Date.now() - at, heard.slice(n).join(', '));
  if (!ok) { put(''); await nap(500); put('key Escape Escape 27', 'key Escape Escape 27'); await nap(1000); console.log('   later', heard.slice(n).join(', ')); }
}
console.log('crash', await close()); server.close(); process.exit(0);
