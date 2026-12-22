// What the followed Chrome asks DNS when it loads real addresses on this machine's own resolver configuration, read
// from the NetLog of each load. A DNS_TRANSACTION is Chrome's built-in client's and names its host and query type
// (1 A, 28 AAAA, 65 HTTPS), the attempts beneath it saying how it was sent; a HOST_RESOLVER_SYSTEM_TASK is a lookup
// through the system's resolver. AAAA is asked only where Chrome's IPv6 reachability check passes, so its answer is
// read too.
//
//   node testing/dns_query_capture.mjs --chrome <binary> [--wait <ms>] [--start-wait <ms>] <url>...
//
// Each address is watched for `--wait` (20 s) from the log's first event, which must come within `--start-wait`
// (120 s). Exits 1 where an address's log holds no events, naming it, or no resolver event was logged at all.

import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { launchChrome, watchFromStart } from './chrome_launch.mjs';

const args = process.argv.slice(2);
const flag = (name) => { const i = args.indexOf(name); return i < 0 ? null : args.splice(i, 2)[1]; };
const chrome = flag('--chrome');
const wait = Number(flag('--wait') || 20000);
const startWait = Number(flag('--start-wait') || 120000);
const urls = args;
if (!chrome || !urls.length || !(wait > 0) || !(startWait > 0)) {
  console.error('usage: node testing/dns_query_capture.mjs --chrome <binary> [--wait <ms>] [--start-wait <ms>] <url>...');
  process.exit(2);
}

const readLog = (log) => existsSync(log) ? readFileSync(log, 'utf8') : '';

// One run per address, each from launchChrome's fresh profile, so no host cache or stored HTTPS record answers
// before the resolver does. A headed Chrome does not exit once a page has loaded, so each run is stopped `wait`
// milliseconds after its log's first event; null where none came within `startWait`.
async function capture(url) {
  const dir = mkdtempSync(join(tmpdir(), 'dns-query-capture-'));
  const log = join(dir, 'netlog.json');
  const c = launchChrome(chrome, url, [`--log-net-log=${log}`, '--net-log-capture-mode=Default']);
  const took = await watchFromStart(() => /"events":\s*\[\s*\{/.test(readLog(log)), wait, startWait);
  await c.stop();
  const text = readLog(log).trimEnd();
  rmSync(dir, { recursive: true, force: true });
  if (took === null) {
    console.error(`${url}: Chrome's NetLog holds no event ${startWait} ms after the launch (${text.length} bytes written)`);
    return null;
  }
  console.error(`${url}: the first NetLog event came ${took} ms after the launch`);
  try { return JSON.parse(text); } catch { return JSON.parse(closed(text)); }
}

/* A NetLog cut short, ended after its last whole event. Chrome writes one event a line, then `]}`, and a stop can
   fall anywhere between them. */
function closed(text) {
  const lines = text.split('\n');
  while (lines.length) {
    const event = lines.pop().replace(/[,\]\s]*$/, '');
    try { JSON.parse(event); } catch { continue; }
    return [...lines, event].join('\n') + ']}';
  }
  throw new Error('the NetLog holds no whole event');
}

/* How a transaction's attempt was sent, by its event (net/log/net_log_event_type_list.h). */
const ATTEMPT = { DNS_TRANSACTION_ATTEMPT: 'udp', DNS_TRANSACTION_TCP_ATTEMPT: 'tcp',
                  DNS_TRANSACTION_HTTPS_ATTEMPT: 'doh', DNS_TRANSACTION_PLATFORM_ATTEMPT: 'platform' };

const byHost = new Map(), systemHosts = new Map(), ipv6Reachable = new Set();
let system = 0, dnsTasks = 0;

/* Adds one run's resolver events to byHost and the task counts. */
function read(netlog) {
  const name = Object.fromEntries(Object.entries(netlog.constants.logEventTypes).map(([k, v]) => [v, k]));
  const sourceName = Object.fromEntries(Object.entries(netlog.constants.logSourceType).map(([k, v]) => [v, k]));
  const hostBySource = new Map(), attemptsBySource = new Map();
  // A system task logs on its job, a job names the request that made it, and a request names its host.
  const hostByRequest = new Map(), requestByJob = new Map();
  for (const e of netlog.events) {
    const type = name[e.type];
    if (type === 'HOST_RESOLVER_MANAGER_REQUEST' && e.phase === 1) hostByRequest.set(e.source.id, e.params.host);
    if (type === 'HOST_RESOLVER_MANAGER_JOB' && e.phase === 1) requestByJob.set(e.source.id, e.params.source_dependency.id);
    if (type === 'HOST_RESOLVER_MANAGER_IPV6_REACHABILITY_CHECK') ipv6Reachable.add(e.params.ipv6_available);
    if (type === 'HOST_RESOLVER_SYSTEM_TASK' && e.phase === 1) {
      system++;
      const host = hostByRequest.get(requestByJob.get(e.source.id)) ?? '(no request)';
      systemHosts.set(host, (systemHosts.get(host) || 0) + 1);
    }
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
  console.log(`${host}\t${[...h.types].join(',')}\t${[...h.attempts].sort().join(',')}`);
}
for (const [host, n] of [...systemHosts].sort()) console.log(`system task\t${host}\t${n}`);
console.log(`system tasks\t${system}`);
console.log(`dns tasks\t${dnsTasks}`);
console.log(`ipv6 reachable\t${[...ipv6Reachable].join(',')}`);
if (system === 0 && dnsTasks === 0) {
  console.error('the log holds no resolver task: no lookup was measured');
  process.exit(1);
}
if (unlogged) {
  console.error(`${unlogged} of ${urls.length} addresses left no NetLog events, so their lookups were not measured`);
  process.exit(1);
}
