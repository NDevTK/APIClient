/* The joined document's replay gate: a document joins an agent after its members' births, under RAM pressure, and
 * a member that took the join is sold and rebuilt by re-execution. `node engine/joingate.mjs [path-to-native-binary]`,
 * after `node engine/build.mjs native`.
 *
 * Three documents on one loopback port: the seed `localhost/a` forks on `location.hash`, creates a cross-origin
 * `127.0.0.1/b` frame, and keeps every arm working through a chain of tasks; `b` frames `localhost/c`, which
 * `engine/trusted.mjs` joins into the seed's instance (one instance per origin-keyed agent cluster), and `c`
 * fetches `/api/joined`. `--ram-share 1` makes every rest sell the lowest-value member, so members that took the
 * join are rebuilt from the baseline and take it again where their paths did (solver/engine.c's flow_join_take),
 * which the dev build's stand and work series asserts check move for move (solver/flow.c's flow_resume_meet).
 *
 * Verdicts: PASS needs every instance to exit without an `@WHY`, the joined document's request at the wire, and
 * the joining instance's last census to show a take (`joinsTaken`) and a take by a replay (`joinsReplayed`), the
 * reachability witness; a run whose replay never met a join is NOT REACHED, never a pass. */
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ENGINE = dirname(fileURLToPath(import.meta.url));
const bin = process.argv[2] || join(ENGINE, 'host', 'out', 'qjs-native-none');
if (!existsSync(bin)) {
  console.error(`[joingate] no native host at ${bin} — build it with \`node engine/build.mjs native\``);
  process.exit(2);
}

/* The seed: the frame is created before any fork, so its navigation is the page's own unforced act; each of the
   four arms then runs sixty tasks, so members born before the join are still working when it arrives. */
const SEED = (port) => `<!doctype html><html><body><script>
var f = document.createElement('iframe'); f.src = 'http://127.0.0.1:${port}/b'; document.body.appendChild(f);
var k = location.hash, n = 0;
if (k.indexOf('a') >= 0) n += 1;
if (k.indexOf('b') >= 0) n += 2;
function spin(i) { var s = 0; for (var j = 0; j < 20000; j++) s += j;
  if (i < 60) setTimeout(function () { spin(i + 1); }, 0); else fetch('/api/root?n=' + n + '&s=' + s); }
spin(0);
</script></body></html>`;
const PEER = (port) => `<!doctype html><html><body><iframe src="http://localhost:${port}/c"></iframe></body></html>`;
const JOINED = `<!doctype html><html><body><script>fetch('/api/joined?x=' + document.URL.length);</script></body></html>`;

const wire = [];
const server = createServer((req, res) => {
  wire.push(`${req.headers.host} ${req.url}`);
  const html = (b) => { res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' }); res.end(b); };
  if (req.url === '/a') return html(SEED(port));
  if (req.url === '/b') return html(PEER(port));
  if (req.url === '/c') return html(JOINED);
  res.writeHead(200, { 'content-type': 'application/json' });
  res.end('{}');
});
await new Promise((r) => server.listen(0, r));
const port = server.address().port;
const child = spawn(process.execPath, [join(ENGINE, 'trusted.mjs'), `http://localhost:${port}/a`, bin, '--ram-share', '1'],
                    { stdio: ['ignore', 'pipe', 'pipe'] });
let out = '';
child.stdout.on('data', (d) => { out += d; });
child.stderr.on('data', (d) => { out += d; process.stderr.write(d); });
const exit = await new Promise((r) => child.on('close', (c, s) => r({ code: c, signal: s })));
server.close();

/* Each instance's last `@COLD` census, by the tag trusted.mjs prefixes its records with. */
const last = new Map();
for (const m of out.matchAll(/^\[trusted\] \[([^\]\n]*)\] @COLD#\d+ @COLD (\{.*\})$/gm)) last.set(m[1], JSON.parse(m[2]));
const whys = [...out.matchAll(/@WHY (\{.*\})/g)].map((m) => m[1]);
const joiners = [...last].filter(([, c]) => c.joinsTaken > 0);
const said = (why) => { console.log(`[joingate] ${why}`); };
said(`zone exit ${exit.code}/${exit.signal}; wire: ${wire.join(', ')}`);
for (const [tag, c] of last)
  said(`[${tag}] joinsTaken ${c.joinsTaken} joinsReplayed ${c.joinsReplayed} sold ${c.sold} rebuilt ${c.rebuilt}`);
if (whys.length || exit.code !== 0) {
  said(`DEFECT — ${whys.length} @WHY record(s): ${whys.join(' ; ')}`);
  process.exit(1);
}
if (!wire.some((w) => w.includes('/api/joined')) || joiners.length !== 1) {
  said(`DEFECT — the joined document's request is ${wire.some((w) => w.includes('/api/joined')) ? '' : 'not '}at the ` +
       `wire and ${joiners.length} instance(s) took a join; one instance holds the seed's origin`);
  process.exit(1);
}
if (!(joiners[0][1].joinsReplayed > 0)) {
  said('NOT REACHED — no rebuilt member took the join again, so the replay this gate is about never ran');
  process.exit(1);
}
said('PASS');
