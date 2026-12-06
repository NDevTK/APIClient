// What the followed Chrome asks DNS when it loads real addresses on this machine's own resolver configuration:
// Chrome headless loads each address with its NetLog on (--log-net-log), and this reads the log's resolver
// events back. Each DNS_TRANSACTION Chrome's built-in client starts names its hostname and query type
// (net/dns/dns_transaction.cc NetLogStartParams: 1 A, 28 AAAA, 65 HTTPS), and the attempts beneath it say how
// it was sent (udp, tcp, doh for DNS over HTTPS, platform); a HOST_RESOLVER_SYSTEM_TASK is a lookup through the
// system's resolver (getaddrinfo), which asks no HTTPS record.
//
//   node testing/dns_query_capture.mjs --chrome <binary> <url>...
//
// Prints `<hostname>\t<query types>\t<attempt kinds>` per hostname a transaction asked, then
// `system tasks\t<count>` and `dns tasks\t<count>`, and exits 1 if Chrome wrote no log or the log holds no
// resolver event at all (a lookup that never ran measured nothing).

import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const args = process.argv.slice(2);
const at = args.indexOf('--chrome');
if (at < 0 || !args[at + 1] || args.length < 3) {
  console.error('usage: node testing/dns_query_capture.mjs --chrome <binary> <url>...');
  process.exit(2);
}
const chrome = args[at + 1];
const urls = args.filter((_, i) => i !== at && i !== at + 1);

// One headless run per address (--dump-dom loads one and exits once it has loaded), each with a fresh profile,
// so no host cache or stored HTTPS record answers before the resolver does.
function capture(url) {
  const dir = mkdtempSync(join(tmpdir(), 'dns-query-capture-'));
  const log = join(dir, 'netlog.json');
  // Chrome's own sandbox is off, as testing/wire_capture.mjs runs it: it refuses root, and Ubuntu 24.04's
  // AppArmor denies it the user namespaces it needs; it decides nothing the resolver asks. Chrome for Testing
  // applies fieldtrial_testing_config unless told not to, and a stock Chrome runs on its features' defaults.
  const r = spawnSync(chrome, ['--headless=new', '--no-first-run', '--no-default-browser-check', '--no-sandbox',
                               '--disable-field-trial-config',
                               `--user-data-dir=${join(dir, 'profile')}`, `--log-net-log=${log}`,
                               '--net-log-capture-mode=Default', '--dump-dom', url],
                      { encoding: 'utf8', maxBuffer: 1 << 28, timeout: 120000 });
  if (r.status !== 0) {
    console.error(`chrome exited ${r.status} loading ${url}${r.error ? ' (' + r.error.message + ')' : ''}\n` +
                  (r.stderr || '').slice(-4000));
    process.exit(1);
  }
  // A NetLog file Chrome ends cleanly is one JSON object; one cut short lacks the closing `]}`.
  let text = readFileSync(log, 'utf8').trimEnd();
  if (!text.endsWith('}')) text = text.replace(/,?\s*$/, ']}');
  rmSync(dir, { recursive: true, force: true });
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

for (const url of urls) read(capture(url));
for (const [host, h] of [...byHost].sort()) {
  console.log(`${host}\t${[...h.types].sort((a, b) => a - b).join(',')}\t${[...h.attempts].sort().join(',')}`);
}
console.log(`system tasks\t${system}`);
console.log(`dns tasks\t${dnsTasks}`);
if (system === 0 && dnsTasks === 0) {
  console.error('the log holds no resolver task: no lookup was measured');
  process.exit(1);
}
