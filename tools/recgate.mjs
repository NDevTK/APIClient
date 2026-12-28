#!/usr/bin/env node
/* The call-graph recursion census of the renderer and the rasterizer: every cycle of direct calls and tail calls in the test programs
 * of their crates that renderer/recursion.txt does not name. A cycle is recursion on the machine's stack, which a path cannot park
 * inside and whose depth an input can grow until the stack overflows. The graph comes from the program's own disassembly, so it is
 * what compiled, after inlining. A call through a function pointer does not appear there, so the count is a floor.
 *
 *   node tools/recgate.mjs --renderer [<crate> ...]
 *
 * With crates it reads the unit tests of those alone (`renderer-web`), for who has changed them, and says nothing of the names in
 * renderer/recursion.txt that it does not meet.
 * Exit 0: no cycle. 1: cycles found, or one named that is in none. 2: the census could not be taken (no objdump, or its own control
 * failed), so nothing was judged. */

import { execFileSync, spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { crates } from './crates.mjs';

const argv = process.argv.slice(2);
const die = (msg) => { console.error('[recgate] ' + msg); process.exit(2); };

/* Strongly connected components of `edges` (Map name -> Set of names) that are cycles: more than one member, or
   one member that calls itself. Iterative Tarjan, so the census has no recursion of its own. */
function cycles(edges) {
  const index = new Map(), low = new Map(), on = new Set(), st = [], out = [];
  let next = 0;
  for (const root of edges.keys()) {
    if (index.has(root)) continue;
    const work = [[root, [...(edges.get(root) || [])], 0]];
    index.set(root, next); low.set(root, next); next++; st.push(root); on.add(root);
    while (work.length) {
      const top = work[work.length - 1];
      const [v, succ] = top;
      if (top[2] < succ.length) {
        const w = succ[top[2]++];
        if (!index.has(w)) {
          index.set(w, next); low.set(w, next); next++; st.push(w); on.add(w);
          work.push([w, [...(edges.get(w) || [])], 0]);
        } else if (on.has(w)) low.set(v, Math.min(low.get(v), index.get(w)));
        continue;
      }
      work.pop();
      if (work.length) { const u = work[work.length - 1][0]; low.set(u, Math.min(low.get(u), low.get(v))); }
      if (low.get(v) !== index.get(v)) continue;
      const comp = [];
      for (;;) { const w = st.pop(); on.delete(w); comp.push(w); if (w === v) break; }
      if (comp.length > 1 || (edges.get(v) || new Set()).has(v)) out.push(comp.sort());
    }
  }
  return out;
}

/* The control: invented graphs whose cycles are known, so a census that cannot find a cycle cannot pass. */
function control() {
  const g = (pairs) => {
    const m = new Map();
    for (const [a, b] of pairs) { if (!m.has(a)) m.set(a, new Set()); if (b) m.get(a).add(b); }
    return m;
  };
  const cases = [
    [g([['a', 'b'], ['b', 'c']]), 0],
    [g([['a', 'a']]), 1],
    [g([['a', 'b'], ['b', 'a'], ['b', 'c']]), 1],
    [g([['a', 'b'], ['b', 'c'], ['c', 'a'], ['c', 'd'], ['d', 'd']]), 2],
  ];
  for (const [graph, want] of cases)
    if (cycles(graph).length !== want) die(`its own control failed: an invented graph with ${want} cycle(s) read ` +
                                           `${cycles(graph).length}, so a reading of the binary would mean nothing`);
}

/* The direct calls and tail calls of a binary: each function's address, and the functions it reaches. The disassembly is
   streamed, since a program's may run past what one string may hold. */
async function calls(bin) {
  const fnRe = /^([0-9a-f]+) <([^>]+)>:$/;
  const callRe = /\s(call|jmp)\s+[0-9a-f]+ <([^>+]+)(\+0x[0-9a-f]+)?>/;
  const addr = new Map(), edges = new Map();
  let cur = null;
  const od = spawn('objdump', ['-d', '--no-show-raw-insn', bin], { stdio: ['ignore', 'pipe', 'inherit'] });
  const odExit = new Promise((resolve) => { od.on('error', (e) => die(`objdump could not run: ${e.message}`)); od.on('close', resolve); });
  for await (const line of createInterface({ input: od.stdout, crlfDelay: Infinity })) {
    const f = fnRe.exec(line);
    if (f) { cur = f[2]; addr.set(cur, f[1]); if (!edges.has(cur)) edges.set(cur, new Set()); continue; }
    if (cur === null) continue;
    const c = callRe.exec(line);
    /* A call or tail jump to a function's first instruction; a jump back to one's own entry is a loop. */
    if (!c || c[3] || c[2].endsWith('@plt') || (c[1] === 'jmp' && c[2] === cur)) continue;
    edges.get(cur).add(c[2]);
  }
  const odCode = await odExit;
  if (odCode !== 0) die(`objdump exited ${odCode} on ${bin}, so the graph is partial and nothing was judged`);
  if (!addr.has('main')) die(`${bin} disassembled to no \`main\`, so it is not a program this census reads`);
  return { addr, edges };
}

/* The programs link Rust's library, whose own cycles are not judged. */
async function renderer(asked) {
  const root = fileURLToPath(new URL('../renderer/', import.meta.url));
  const fixed = readFileSync(root + 'recursion.txt', 'utf8').split('\n').filter((l) => l && !l.startsWith('#')).map((l) => {
    const [name, reason] = l.split(': ');
    if (!reason) die(`renderer/recursion.txt names ${l} without its reason`);
    /* `<_>` stands for whatever a type is made over. */
    const is = new RegExp(`^${name.split('<_>').map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('<.+>')}$`);
    return { name, is, met: false };
  });
  /* The renderer's tests link the crates beside it that it uses; the rasterizer has only its own. */
  const which = asked.length ? [...asked.flatMap((c) => ['-p', c]), '--lib'] : ['-p', 'renderer-*', '-p', 'raster'];
  const built = execFileSync('cargo', ['test', ...which, '--no-run', '--quiet', '--message-format=json'],
                             { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });
  const programs = built.split('\n').filter(Boolean).map((l) => JSON.parse(l)).map((m) => m.executable).filter(Boolean);
  if (!programs.length) die('cargo named no test program');
  const bad = new Set();
  let functions = 0;
  /* The renderer's crates and those that it shares with the host, in a symbol and in the text of one. */
  const shared = crates().filter((of) => !['host', 'messages', 'renderer', 'renderer_process'].includes(of));
  const ours = { mangled: new RegExp(`renderer_|\\d(${shared.join('|')})\\d`), plain: new RegExp(`^<?(renderer_|(${shared.join('|')})::)`) };
  const reads = async (program) => {
    const { addr, edges } = await calls(program);
    const own = [...addr.keys()].filter((n) => ours.mangled.test(n));
    if (!own.length) die(`${program} has no function of the renderer's crates, so its names were not read`);
    functions += own.length;
    for (const comp of cycles(edges)) {
      const names = execFileSync('c++filt', comp, { encoding: 'utf8' }).trim().split('\n').map((n) => n.replace(/\[[0-9a-f]+\]/g, ''));
      /* A library's own cycle over a closure of ours has our name in its type alone; if the closure is in it, by itself. */
      if (!names.some((n) => ours.plain.test(n))) continue;
      const known = fixed.find((f) => names.some((n) => f.is.test(n)));
      if (known) known.met = true; else bad.add(names.join(' -> '));
    }
  };
  /* Three at a time: each graph is held whole while it is judged. */
  const left = [...programs];
  await Promise.all([1, 2, 3].map(async () => { while (left.length) await reads(left.pop()); }));
  if (asked.length) for (const f of fixed) f.met = true;
  for (const line of bad) console.log(`[recgate] REFUSED ${line}`);
  for (const f of fixed) if (!f.met) console.log(`[recgate] renderer/recursion.txt names ${f.name}, which is in no cycle: take it out`);
  console.log(`[recgate] ${bad.size} cycle(s) not named in renderer/recursion.txt over ${functions} function(s) of the crates in ` +
              `${programs.length} test program(s); a call through a function pointer is not read, so this count is a floor`);
  return bad.size || fixed.some((f) => !f.met) ? 1 : 0;
}

control();
if (argv[0] !== '--renderer' || argv.slice(1).some((c) => c.startsWith('-'))) die('usage: node tools/recgate.mjs --renderer [<crate> ...]');
process.exit(await renderer(argv.slice(1)));
