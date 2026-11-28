// engine/zone.mjs as testing/egress_native_register.mjs hands it to a row file: the same exports, with loadZone
// installing the native egress answer on every zone that holds safe-fetch.js. The zone's statements (the table
// as a host stated it, each permission, widening and withdrawal at the top level) are kept in order and replayed
// into testing/native/egress_answer.rs before each question, with the attacker site and the request's facts.
"use strict";
import { execFileSync } from 'node:child_process';
import { appendFileSync } from 'node:fs';
import { join } from 'node:path';
import * as real from '../engine/zone.mjs';

export * from '../engine/zone.mjs';

const BIN = process.env.EGRESS_NATIVE_BIN;
const LOG = process.env.EGRESS_NATIVE_LOG;
if (!BIN || !LOG) throw new Error('testing/egress_native_zone.mjs runs under testing/egress_native.mjs, which names the binary and the log');
let zones = 0;

const docWords = (d) => `${d.reach},${d.driven},${d.pinned}`;

/* safe-fetch.js's facts object as egress_answer's decide line, every fact stated. */
function decideLine(f) {
  const headers = f.headers === null || f.headers === undefined ? 'absent' : f.headers.map((h) => h[2]).join(',');
  return ['decide', `url=${f.url.href}`, `destination=${f.destination}`, `provenance=${f.provenance}`,
          `doc=${docWords(f.doc)}`, `pinned=${f.pinned}`, `actor=${f.actor}`, `driven=${f.driven}`,
          `address=${f.address}`, `body=${f.bodyClass}`, `method=${f.method}`,
          `credentialed=${f.credentialed ? 'yes' : 'no'}`, `headers=${headers}`].join('\t');
}

/* egress_answer's reply as safe-fetch.js's decision: the vector, what admitted it, and the refusal. */
function parseAnswer(out) {
  const [vline, aline] = out.trim().split('\n');
  /* An address the zone's URL parser refuses: no vector, and a refusal no JavaScript answer spells. */
  if (vline.startsWith('unparsed\t')) return { vector: null, admittedBy: null, refusal: vline };
  const vector = Object.create(null);
  for (const kv of vline.split('\t').slice(1)) { const i = kv.indexOf('='); vector[kv.slice(0, i)] = kv.slice(i + 1); }
  const a = aline.split('\t');
  if (a[0] === 'refused') return { vector, admittedBy: null, refusal: a[1] };
  if (a[1] === 'default') return { vector, admittedBy: { kind: 'default', arm: Number(a[2]), why: a[3] }, refusal: null };
  return { vector, admittedBy: { kind: 'widened', origin: a[2] }, refusal: null };
}

function install(z) {
  const log = join(LOG, `${process.pid}-${zones++}`);
  appendFileSync(log, 'zone\n');
  const statements = [];
  let depth = 0;
  const record = (line) => { if (depth === 0) statements.push(line); };
  const wrap = (name, after) => {
    const orig = z[name];
    z[name] = function (...args) {
      depth++;
      let r;
      try { r = orig.apply(this, args); } finally { depth--; }
      after(args, r);
      return r;
    };
  };
  wrap('safeFetchEgressStated', ([table]) => {
    for (const origin of Object.keys(table)) {
      const e = table[origin];
      if (typeof e !== 'object' || e === null || Array.isArray(e) || Object.values(e).some((v) => !Array.isArray(v))) continue;
      for (const name of Object.keys(e)) record(['row', origin, name, e[name].join(',')].join('\t'));
    }
    record('stated');
  });
  wrap('safeFetchPermit', ([o, s, v, allow]) => record(['permit', o, s, v, allow ? 'allow' : 'withdraw'].join('\t')));
  wrap('safeFetchWiden', ([o]) => record(`widen\t${o}`));
  wrap('safeFetchUnwiden', ([o]) => record(`unwiden\t${o}`));

  const ask = (question, js) => {
    const site = z.attackerSiteNow();
    const input = [...statements, ...(site ? [`attacker-site\t${site.site}`] : []), question].join('\n') + '\n';
    appendFileSync(log, 'asked\t1\n');
    let out;
    try {
      out = execFileSync(BIN, { input, stdio: ['pipe', 'pipe', 'pipe'] }).toString();
    } catch (e) {
      appendFileSync(log, `differ\t${question}\n`);
      console.log(`  NATIVE EGRESS ABORTED where the oracle answered ${JSON.stringify(js)}: ${question}\n` +
                  String(e.stderr || e.message));
      throw e;
    }
    return parseAnswer(out);
  };
  const same = (q, js, c) => {
    const a = JSON.stringify({ vector: js.vector, admittedBy: js.admittedBy, refusal: js.refusal });
    const b = JSON.stringify(c);
    if (a === b) return;
    appendFileSync(log, `differ\t${q}\n`);
    console.log(`  NATIVE EGRESS DIFFERS: ${q}\n    oracle ${a}\n    native ${b}`);
  };

  const jsDecide = z._firingDecision;
  z._firingDecision = function (facts) {
    const js = jsDecide(facts);
    const q = decideLine(facts);
    const c = ask(q, js);
    same(q, js, c);
    return c;
  };
  const jsCross = z.safeFetchCrossDocumentRefusal;
  z.safeFetchCrossDocumentRefusal = function (act) {
    const js = jsCross(act);
    const q = ['cross', act.targetOrigin, act.marks, docWords(act.doc)].join('\t');
    const c = ask(q, js);
    if (c.refusal !== js) {
      appendFileSync(log, `differ\t${q}\n`);
      console.log(`  NATIVE EGRESS DIFFERS: ${q}\n    oracle ${JSON.stringify(js)}\n    native ${JSON.stringify(c.refusal)}`);
    }
    return c.refusal;
  };
  return z;
}

export function loadZone(sandbox, extra = []) {
  const z = real.loadZone(sandbox, extra);
  if (typeof z._firingDecision === 'function') install(z);
  return z;
}
