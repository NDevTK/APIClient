// What the followed Chrome asks DNS when it loads real addresses on this machine's own resolver configuration:
// Chrome (testing/chrome_launch.mjs) loads each address with its NetLog on (--log-net-log), and this reads the
// log's resolver events back. Each DNS_TRANSACTION Chrome's built-in client starts names its hostname and query type
// (net/dns/dns_transaction.cc NetLogStartParams: 1 A, 28 AAAA, 65 HTTPS), and the attempts beneath it say how
// it was sent (udp, tcp, doh for DNS over HTTPS, platform); a HOST_RESOLVER_SYSTEM_TASK is a lookup through the
// system's resolver (getaddrinfo), which asks no HTTPS record.
//
//   node testing/dns_query_capture.mjs --chrome <binary> [--wait <ms>] <url>...
//
// Prints `<hostname>\t<query types>\t<attempt kinds>` per hostname a transaction asked, then
// `system tasks\t<count>` and `dns tasks\t<count>`, and exits 1 if any address's log holds no events, naming the
// address, or the logs hold no resolver event at all (a lookup that never ran measured nothing).

import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { launchChrome } from './chrome_launch.mjs';

const args = process.argv.slice(2);
const flag = (name) => { const i = args.indexOf(name); return i < 0 ? null : args.splice(i, 2)[1]; };
const chrome = flag('--chrome');
const wait = Number(flag('--wait') || 20000);
const urls = args;
if (!chrome || !urls.length || !(wait > 0)) {
  console.error('usage: node testing/dns_query_capture.mjs --chrome <binary> [--wait <ms>] <url>...');
  process.exit(2);
}

// One run per address, each from launchChrome's fresh profile, so no host cache or stored HTTPS record answers
// before the resolver does. A headed Chrome does not exit once a page has loaded, so each run is stopped after
// `wait` milliseconds, which a reading states.
async function capture(url) {
  const dir = mkdtempSync(join(tmpdir(), 'dns-query-capture-'));
  const log = join(dir, 'netlog.json');
  const c = launchChrome(chrome, url, [`--log-net-log=${log}`, '--net-log-capture-mode=Default']);
  await new Promise((r) => setTimeout(r, wait));
  await c.stop();
  // A NetLog file Chrome ends cleanly is one JSON object; one cut short lacks the closing `]}`. One with no
  // events array yet (Chrome had written nothing, or only part of its constants) measured nothing.
  let text = readFileSync(log, 'utf8').trimEnd();
  rmSync(dir, { recursive: true, force: true });
  if (!/"events":\s*\[/.test(text)) {
    console.error(`${url}: Chrome's NetLog holds no events array (${text.length} bytes written in ${wait} ms)`);
    return null;
  }
  if (!text.endsWith('}')) text = text.replace(/,?\s*$/, ']}');
  return JSON.parse(text);
}

/* How a transaction's attempt was sent, by its event (net/log/net_log_event_type_list.h). */
const ATTEMPT = { DNS_TRANSACTION_ATTEMPT: 'udp', DNS_TRANSACTION_TCP_ATTEMPT: 'tcp',
                  DNS_TRANSACTION_HTTPS_ATTEMPT: 'doh', DNS_TRANSACTION_PLATFORM_ATTEMPT: 'platform' };

const byHost = new Map();
let system = 0, dnsTasks = 0;

/* Adds one run's resolver events to byHost and the task counts. */
function read(netlog) {
  const name = Object.fromEntries(Object.entries(netlog.constants.logEventTypes).map(([k, v]) => [v, k]));
  const sourceName = Object.fromEntries(Object.entries(netlog.constants.logSourceType).map(([k, v]) => [v, k]));
  const hostBySource = new Map(), attemptsBySource = new Map();
  for (const e of netlog.events) {
    const type = name[e.type];
    if (type === 'HOST_RESOLVER_SYSTEM_TASK' && e.phase === 1) system++;
    if (type === 'HOST_RESOLVER_DNS_TASK' && e.phase === 1) dnsTasks++;
    if (sourceName[e.source.type] !== 'DNS_TRANSACTION') continue;
    if (type === 'DNS_TRANSACTION' && e.phase === 1) {
      const h = byHost.get(e.params.hostname) || { types: new Set(), attempts: new Set() };
      h.types.add(e.params.query_type);
      byHost.set(e.params.hostname, h);
      hostBySource.set(e.source.id, e.params.hostname);
    } else if (/^DNS_TRANSACTION_.*ATTEMPT$/.test(type)) {
      attemptsBySource.set(e.source.id, (attemptsBySource.get(e.source.id) || new Set()).add(type));
    }
  }
  for (const [id, kinds] of attemptsBySource) {
    const h = byHost.get(hostBySource.get(id));
    if (h) for (const k of kinds) h.attempts.add(ATTEMPT[k] || k);
  }
}

let unlogged = 0;
for (const url of urls) {
  const netlog = await capture(url);
  if (netlog) read(netlog);
  else unlogged++;
}
for (const [host, h] of [...byHost].sort()) {
  console.log(`${host}\t${[...h.types].sort((a, b) => a - b).join(',')}\t${[...h.attempts].sort().join(',')}`);
}
console.log(`system tasks\t${system}`);
console.log(`dns tasks\t${dnsTasks}`);
if (system === 0 && dnsTasks === 0) {
  console.error('the log holds no resolver task: no lookup was measured');
  process.exit(1);
}
if (unlogged) {
  console.error(`${unlogged} of ${urls.length} addresses left no NetLog events, so their lookups were not measured`);
  process.exit(1);
}
