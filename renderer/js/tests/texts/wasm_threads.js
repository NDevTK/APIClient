const u = (n) => { const all = []; do { const b = n & 127; n >>>= 7; all.push(n ? b | 128 : b); } while (n); return all; };
const s = (n) => { const all = []; for (;;) { const b = n & 127; n >>= 7; if (n === 0 && !(b & 64) || n === -1 && b & 64) { all.push(b); return all; } all.push(b | 128); } };
const vec = (all) => [...u(all.length), ...all.flat()], name = (t) => vec([...t].map((c) => c.charCodeAt(0)));
const section = (id, all) => all && all.length ? [id, ...u(vec(all).length), ...vec(all)] : [];
const I32 = 0x7F, I64 = 0x7E, func = (p, r) => [0x60, ...vec(p), ...vec(r)], get = (i) => [0x20, ...u(i)], tries = (what) => { try { return what(); } catch (e) { return `${e.name}: ${e.message}`; } };
/* funcs: [name, type, body]; memory: its limits, or an import of them. */
const make = ({ types, imports = [], funcs = [], memory }) => new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, ...section(1, types), ...section(2, imports), ...section(3, funcs.map((of) => u(of[1]))), ...section(5, memory ? [memory] : []),
  ...section(7, [...funcs.map((of, i) => [...name(of[0]), 0, ...u(i)]), ...(memory ? [[...name('memory'), 2, 0]] : [])]), ...section(10, funcs.map(([, , body]) => { const code = [0, ...body.flat(Infinity), 0x0B]; return [...u(code.length), ...code]; }))]);
const run = (of, imports) => new WebAssembly.Instance(new WebAssembly.Module(make(of)), imports).exports, atomic = (n, align, offset = 0) => [0xFE, ...u(n), align, ...u(offset)];
// Every access of every kind of number, over a memory of either kind.
const KINDS = [[I32, 2], [I64, 3], [I32, 0], [I32, 1], [I64, 0], [I64, 1], [I64, 2]], DOES = ['load', 'store', 'add', 'sub', 'and', 'or', 'xor', 'xchg', 'cmpxchg'];
const types = [], funcs = [];
DOES.forEach((does, d) => KINDS.forEach(([of, align], k) => {
  const count = d === 0 ? 0 : d === 8 ? 2 : 1, params = [I32, ...Array(count).fill(of)];
  types.push(func(params, d === 1 ? [] : [of])); funcs.push([`${does}${k}`, types.length - 1, [params.map((_, i) => get(i)), atomic(0x10 + d * 7 + k, align, 8)]]);
}));
types.push(func([I32, I32], [I32]), func([I32, I32, I64], [I32]), func([I32, I64, I64], [I32]), func([], []), func([I32], [I32]));
funcs.push(['notify', types.length - 5, [get(0), get(1), atomic(0, 2, 8)]], ['wait', types.length - 4, [get(0), get(1), get(2), atomic(1, 2, 8)]], ['wait64', types.length - 3, [get(0), get(1), get(2), atomic(2, 3, 8)]], ['fence', types.length - 2, [[0xFE, 3, 0]]], ['grow', types.length - 1, [get(0), [0x40, 0]]]);
for (const memory of [[1, 1, 2], [3, 1, 2]]) {
  const e = run({ types, funcs, memory });
  print(e.memory.buffer.constructor.name, Object.isFrozen(e.memory.buffer), e.fence());
  KINDS.forEach(([of], k) => {
    const n = of === I64 ? BigInt : Number, out = [], say = (v) => out.push(v);
    say(e[`store${k}`](8, n(-3))); say(e[`load${k}`](8)); say(e[`add${k}`](8, n(5))); say(e[`sub${k}`](8, n(3))); say(e[`or${k}`](8, n(6))); say(e[`and${k}`](8, n(12))); say(e[`xor${k}`](8, n(9))); say(e[`xchg${k}`](8, n(300)));
    say(e[`cmpxchg${k}`](8, n(300), n(7))); say(e[`cmpxchg${k}`](8, n(44), n(9))); say(e[`cmpxchg${k}`](8, e[`load${k}`](8), n(-1))); say(e[`load${k}`](8));
    print(k, out.join(' '), '|', tries(() => e[`load${k}`](1)), '|', tries(() => e[`add${k}`](65536 - 8, n(1))), '|', tries(() => e[`store${k}`](-1, n(1))));
  });
  print(tries(() => e.notify(0, 1)), '|', tries(() => e.notify(1, 1)), '|', tries(() => e.notify(65536, 1)), '|', tries(() => e.wait(0, 1, 0n)), '|', tries(() => e.wait(0, 0, 0n)), '|', tries(() => e.wait(2, 0, 0n)), '|', tries(() => e.wait(65536, 0, 0n)), '|', tries(() => e.wait64(0, 1n, 0n)), '|', tries(() => e.wait64(4, 1n, 0n)));
  if (memory[0] === 3) {
    const i = new Int32Array(e.memory.buffer), was = e.memory.buffer;
    i[4] = 0; const waits = [Atomics.waitAsync(i, 4, 0), Atomics.waitAsync(i, 4, 0)]; print(waits.map((of) => of.async).join(), e.notify(8, 1), e.notify(8, 5), e.notify(8, -1));
    waits.forEach((of, k) => of.value.then((v) => print('woken', k, v)));
    print(e.grow(1), e.grow(1), was === e.memory.buffer, was.byteLength, e.memory.buffer.byteLength, i.length, e.load0(65536), e.memory.buffer === e.memory.buffer, tries(() => { 'use strict'; was.x = 1; return was.x; }));
    const fixed = e.memory.buffer, grown = e.memory.toResizableBuffer(); print(grown === fixed, grown.growable, grown.maxByteLength, fixed.growable, fixed.byteLength, fixed.maxByteLength, Object.isFrozen(grown), e.memory.buffer === grown, new Uint8Array(grown).length, tries(() => grown.grow(131072)));
    print(e.memory.toFixedLengthBuffer() === grown, e.memory.buffer.growable, grown.growable, tries(() => fixed.grow(1)));
  } else print(e.memory.toResizableBuffer().resizable, e.grow(1), e.memory.buffer.byteLength);
}
{ const of = new WebAssembly.Memory({ initial: 1, maximum: 4, shared: true }), a = of.buffer, b = of.toResizableBuffer(), v = new Uint8Array(b), w = new Uint8Array(a); print(a.growable, b.growable, a.maxByteLength, b.maxByteLength, tries(() => b.grow(65537)), '|', tries(() => b.grow(131072)), a.byteLength, b.byteLength, v.length, w.length, of.buffer === b, of.grow(1), of.buffer === b, b.byteLength); }
// Which memories go together, and what is refused before it runs.
const importing = (...limits) => ({ types: [], imports: [[...name('m'), ...name('m'), 2, ...limits]] }), given = (of) => ({ m: { m: new WebAssembly.Memory(of) } });
print(tries(() => run(importing(3, 1, 2), given({ initial: 1, maximum: 2 }))), '|', tries(() => run(importing(1, 1, 2), given({ initial: 1, maximum: 2, shared: true }))), '|', tries(() => Object.keys(run(importing(3, 1, 2), given({ initial: 1, maximum: 2, shared: true }))).length), '|', tries(() => run(importing(3, 1, 2), given({ initial: 1, maximum: 3, shared: true }))));
for (const memory of [[2, 1], [8, 1], [16, 1], [3, 2, 1]]) print(tries(() => Object.keys(run({ types: [], memory })).join()));
const one = (body, params = [I32], results = [I32], memory = [3, 1, 1]) => tries(() => typeof run({ types: [func(params, results)], funcs: [['f', 0, body]], memory }).f);
print(one([get(0), atomic(0x10, 1)]), '|', one([get(0), atomic(0x10, 3)]), '|', one([get(0), atomic(0x4F, 2)]), '|', one([get(0), atomic(9, 2)]), '|', one([get(0), atomic(0x10, 2)], [I32], [I32], null), '|', one([[0xFE, 3, 7]], [], []), '|', one([[0xFE, 3, 0]], [], [], null), '|', ...[one([get(0), atomic(0x11, 3)]), one([atomic(0x10, 2)])].map((why) => why.slice(0, 12)));
print(tries(() => new WebAssembly.Memory({ initial: 1, shared: true })), '|', tries(() => new WebAssembly.Memory({ initial: 1, maximum: 1, shared: 'x' }).buffer.constructor.name), '|', tries(() => new WebAssembly.Memory({ initial: 1, maximum: 1, shared: 0 }).buffer.constructor.name));
