const u = (n) => { const all = []; do { const b = n & 127; n >>>= 7; all.push(n ? b | 128 : b); } while (n); return all; };
const s = (n) => { const all = []; for (;;) { const b = n & 127; n >>= 7; if (n === 0 && !(b & 64) || n === -1 && b & 64) { all.push(b); return all; } all.push(b | 128); } };
const vec = (all) => [...u(all.length), ...all.flat()], name = (t) => vec([...t].map((c) => c.charCodeAt(0)));
const section = (id, all) => all && all.length ? [id, ...u(vec(all).length), ...vec(all)] : [];
const I32 = 0x7F, I64 = 0x7E, F32 = 0x7D, F64 = 0x7C, V = 0x7B, ANY = 0x6E, EQ = 0x6D, I31 = 0x6C, STRUCT = 0x6B, ARRAY = 0x6A, FUNC = 0x70, EXTERN = 0x6F, NONE = 0x71, I8 = 0x78, I16 = 0x77;
const ref = (t) => [0x64, ...s(t)], nul = (t) => [0x63, ...s(t)], abs = (t) => t - 128;
const func = (p, r) => [0x60, ...vec(p), ...vec(r)], struct = (...f) => [0x5F, ...vec(f)], array = (f) => [0x5E, ...[f].flat()];
const f = (t, m = 1) => [...[t].flat(), m], sub = (above, t) => [0x50, ...vec(above.map(u)), ...t], rec = (...all) => [0x4E, ...vec(all)];
const get = (i) => [0x20, ...u(i)], i32 = (n) => [0x41, ...s(n)], i64 = (n) => [0x42, ...s(n)], gc = (n, ...a) => [0xFB, ...u(n), ...a.flat()], call = (i) => [0x10, ...u(i)];
const f64 = (x) => [0x44, ...new Uint8Array(new Float64Array([x]).buffer)];
/* funcs: [name or null, type, locals, body] */
const make = ({ types, imports = [], funcs = [], tables = [], globals = [], elems = [], data = [], mems = [], base = imports.length, exports = [] }) => new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0,
  ...section(1, types), ...section(2, imports), ...section(3, funcs.map((of) => u(of[1]))), ...section(4, tables), ...section(5, mems), ...section(6, globals),
  ...section(7, [...funcs.map((of, i) => of[0] && [...name(of[0]), 0, ...u(i + base)]).filter((of) => of), ...exports]), ...section(9, elems), ...(data.length ? [12, 1, data.length] : []),
  ...section(10, funcs.map(([, , locals, body]) => { const code = [...vec(locals.map((t) => [1, ...[t].flat()])), ...body.flat(Infinity), 0x0B]; return [...u(code.length), ...code]; })), ...section(11, data)]);
const tries = (what) => { try { return what(); } catch (e) { return `${e.name}: ${e.message}`; } };
const run = (of, imports) => new WebAssembly.Instance(new WebAssembly.Module(make(of)), imports).exports;


// Memories and tables that are reached by numbers of 64 bits, and several memories of one module.
const big = (n) => { const all = []; n = BigInt(n); do { const b = Number(n & 127n); n >>= 7n; all.push(n ? b | 128 : b); } while (n); return all; };
const s64 = (n) => { const all = []; n = BigInt(n); for (;;) { const b = Number(n & 127n); n >>= 7n; if (n === 0n && !(b & 64) || n === -1n && b & 64) { all.push(b); return [0x42, ...all]; } all.push(b | 128); } };
const at = (op, memory, offset = 0, align = 0) => [op, ...(memory ? [align | 64, memory] : [align]), ...big(offset)];
const fc = (n, ...a) => [0xFC, n, ...a];
const types = [func([I32], [I32]), func([I32, I32], []), func([], [I32]), func([I32, I32, I32], []), func([I64], [I32]), func([I64, I32], []), func([], [I64]), func([I64], [I64]), func([I64, I64, I64], []), func([I64, I32, I64], []), func([I64, I32, I32], []), func([I32, I64, I32], []), func([I64], [FUNC]), func([I64, FUNC], []), func([FUNC, I64], [I64]), func([I64, FUNC, I64], []), func([V], [V])];
{ // Three memories: one of 32 bits, one more, and a wide one.
  const memory = (n) => ({ 0: [0, 1], 1: [1, 1, 2], 2: [5, 1, 3] })[n];
  const e = run({ types, mems: [0, 1, 2].map(memory), exports: [0, 1, 2].map((i) => [...name('m' + i), 2, i]), data: [[0, ...i32(3), 0x0B, ...name('zero')], [2, 1, ...i32(1), 0x0B, ...name('one')], [2, 2, ...s64(2), 0x0B, ...name('two')], [1, ...name('passive')]], funcs: [
    ...[0, 1].flatMap((m) => [['load' + m, 0, [], [get(0), at(0x2D, m)]], ['store' + m, 1, [], [get(0), get(1), at(0x3A, m)]], ['size' + m, 2, [], [0x3F, m]], ['grow' + m, 0, [], [get(0), 0x40, m]], ['fill' + m, 3, [], [get(0), get(1), get(2), fc(11, m)]], ['init' + m, 3, [], [get(0), get(1), get(2), fc(8, 3, m)]]]),
    ['load2', 4, [], [get(0), at(0x2D, 2)]], ['store2', 5, [], [get(0), get(1), at(0x3A, 2)]], ['size2', 6, [], [0x3F, 2]], ['grow2', 7, [], [get(0), 0x40, 2]], ['fill2', 9, [], [get(0), get(1), get(2), fc(11, 2)]], ['init2', 10, [], [get(0), get(1), get(2), fc(8, 3, 2)]],
    ['far2', 4, [], [get(0), at(0x2D, 2, 0xFFFFFFFFFFFFFFFFn)]], ['far', 4, [], [get(0), at(0x2D, 2, 0x100000000n)]], ['three2', 4, [], [get(0), at(0x2D, 2, 3)]],
    ['copy00', 3, [], [get(0), get(1), get(2), fc(10, 0, 0)]], ['copy01', 3, [], [get(0), get(1), get(2), fc(10, 0, 1)]], ['copy10', 3, [], [get(0), get(1), get(2), fc(10, 1, 0)]], ['copy22', 8, [], [get(0), get(1), get(2), fc(10, 2, 2)]], ['copy20', 10, [], [get(0), get(1), get(2), fc(10, 2, 0)]], ['copy12', 11, [], [get(0), get(1), get(2), fc(10, 1, 2)]],
    ['twice', 0, [I32], [i32(0), at(0x2D, 1), get(0), at(0x2D, 0), 0x6A, get(0), at(0x2D, 1), 0x6A]], ['const2', 2, [], [s64(2), at(0x2D, 2, 1), i32(3), at(0x2D, 0), 0x6A]],
    ['vector', 4, [], [get(0), 0xFD, 0, ...[0x40, 2], 0, 0xFD, 0x15, 5]], ['vectors', 5, [], [get(0), get(1), 0xFD, 15, 0xFD, 11, ...[0x40, 2], 1]], ['lane', 4, [], [get(0), 0xFD, 12, ...Array(16).fill(7), 0xFD, 0x54, ...[0x40, 2], 0, 3, 0xFD, 0x16, 3]],
    ['loop', 0, [I32], [0x03, 0x40, get(1), get(1), at(0x3A, 1, 100), get(1), get(1), at(0x3A, 0, 100), get(1), i32(1), 0x6A, 0x22, 1, get(0), 0x49, 0x0D, 0, 0x0B, get(1), at(0x2D, 1, 99), get(1), at(0x2D, 0, 99), 0x6A]] ] });
  const text = (m, from, to) => String.fromCharCode(...new Uint8Array(e['m' + m].buffer, from, to - from)).replace(/\0/g, '.');
  print([0, 1, 2].map((m) => text(m, 0, 9)), [0, 1].map((m) => e['load' + m](3)), e.load2(3n), e.size0(), e.size1(), e.size2(), e.twice(3), e.const2());
  e.store0(0, 65); e.store1(0, 66); e.store2(0n, 67); print([0, 1, 2].map((m) => text(m, 0, 9)));
  e.copy01(10, 0, 5); e.copy10(20, 3, 4); e.copy22(30n, 0n, 6n); e.copy20(40n, 3, 4); e.copy12(30, 2n, 3); e.copy00(4, 3, 4); print([0, 1, 2].map((m) => text(m, 0, 46)));
  e.fill0(50, 97, 5); e.fill1(50, 98, 5); e.fill2(50n, 99, 5n); e.init0(60, 0, 7); e.init1(60, 1, 3); e.init2(60n, 2, 5); print([0, 1, 2].map((m) => text(m, 48, 70)));
  print(e.grow1(1), e.grow1(1), e.grow2(2n), e.grow2(1n), e.grow2(0x100000000n), e.grow2(-1n), e.grow2(0n), e.size0(), e.size1(), e.size2(), e.m1.buffer.byteLength, e.m2.buffer.byteLength, e.load2(196607n), e.load1(131071));
  print(...[() => e.load1(131072), () => e.load0(65536), () => e.load2(196608n), () => e.load2(-1n), () => e.load2(0x100000000n), () => e.far2(0n), () => e.far2(1n), () => e.far(0n), () => e.far(-0x100000000n), () => e.three2(-3n), () => e.three2(0n), () => e.copy22(0n, 0n, 0x100000000n), () => e.copy22(196608n, 196608n, 0n), () => e.copy22(196609n, 0n, 0n), () => e.copy12(0, 196600n, 9), () => e.copy01(65530, 0, 7), () => e.fill2(-1n, 0, 0n), () => e.fill2(0n, 0, 196609n), () => e.init2(196606n, 0, 3), () => e.init2(0n, 6, 2)].map((f) => String(tries(f))));
  print(e.vector(3n), tries(() => e.vector(196595n)), e.vectors(80n, 7), e.load2(81n), e.load2(97n), e.lane(2n), e.loop(200), e.load0(150), e.load1(299));
}
{ // Tables that are reached so.
  const e = run({ types: [...types, func([I64], [I32])], tables: [[FUNC, 5, 3, 5], [FUNC, 0, 4]], elems: [[0, ...s64(1), 0x0B, ...vec([[0], [1]])], [1, 0, ...vec([[1], [0]])]], funcs: [
    ['a', 2, [], [i32(11)]], ['b', 2, [], [i32(22)]], ['get', 12, [], [get(0), 0x25, 0]], ['set', 13, [], [get(0), get(1), 0x26, 0]], ['size', 6, [], [fc(16, 0)]], ['grow', 14, [], [get(0), get(1), fc(15, 0)]], ['fill', 15, [], [get(0), get(1), get(2), fc(17, 0)]], ['copy', 8, [], [get(0), get(1), get(2), fc(14, 0, 0)]], ['copy01', 10, [], [get(0), get(1), get(2), fc(14, 0, 1)]], ['copy10', 11, [], [get(0), get(1), get(2), fc(14, 1, 0)]], ['init', 10, [], [get(0), get(1), get(2), fc(12, 1, 0)]], ['call', 17, [], [get(0), 0x11, 2, 0]] ], exports: [[...name('t'), 1, 0]] });
  const all = () => [0n, 1n, 2n, 3n, 4n].map((i) => { const v = tries(() => e.get(i)); return v === null ? '-' : typeof v === 'function' ? v() : v; }).join();
  print(all(), e.size(), e.call(1n), e.call(2n), e.t.length, tries(() => e.t.get(1)), e.t.get(1n)()); e.set(0n, e.b); e.copy(2n, 0n, 1n); print(all(), e.grow(e.a, 1n), e.grow(null, 2n), e.grow(null, 1n), e.grow(null, 1n), e.grow(null, -1n), e.size(), all());
  e.fill(3n, e.b, 2n); e.init(0n, 0, 2); e.copy10(0, 1n, 1); e.copy01(4n, 0, 1); print(all());
  print(...[() => e.call(0x100000001n), () => e.call(5n), () => e.get(-1n), () => e.set(5n, null), () => e.fill(0n, null, 6n), () => e.fill(-1n, null, 0n), () => e.copy(0n, 0n, -1n), () => e.init(4n, 0, 2), () => e.copy10(0, 0x100000000n, 0)].map((f) => String(tries(f))));
}
// What a module may state of them, and what an import has to be.
const bad = (of, imports) => { const made = tries(() => new WebAssembly.Module(make({ types, ...of }))); return made instanceof WebAssembly.Module ? tries(() => (new WebAssembly.Instance(made, imports), 'ok')) : made; };
for (const m of [[4, 0], [6, 1], [7, 1, 2], [8, 1], [4, ...big(262144)], [4, ...big(262145)], [5, 0, ...big(2n ** 48n)], [5, 0, ...big(2n ** 48n + 1n)], [5, 2, 1], [0, ...big(65536)], [0, ...big(65537)], [1, 0, ...big(65537)]]) if (m[1] !== 128 || m[0] === 1 || m.length > 4) print(m.join(), bad({ mems: [m] }).slice(0, 170));
for (const t of [[4, 1], [6, 1], [7, 0, 1], [4, ...big(10000001)], [5, 0, ...big(2n ** 40n)], [5, 2, 1]]) print(t.join(), bad({ tables: [[FUNC, ...t]] }).slice(0, 170));
const im = (kind, ...a) => [...name('m'), ...name('x'), kind, ...a];
const wide = new WebAssembly.Memory({ address: 'i64', initial: 1n }), narrow = new WebAssembly.Memory({ initial: 1 }), wideTable = new WebAssembly.Table({ address: 'i64', initial: 1n, element: 'anyfunc' }), table = new WebAssembly.Table({ initial: 1, element: 'anyfunc' });
print(bad({ imports: [im(2, 0, 1)] }, { m: { x: wide } })); print(bad({ imports: [im(2, 4, 1)] }, { m: { x: narrow } })); print(bad({ imports: [im(2, 4, 1)] }, { m: { x: wide } })); print(bad({ imports: [im(2, 4, 2)] }, { m: { x: wide } })); print(bad({ imports: [im(1, FUNC, 0, 1)] }, { m: { x: wideTable } })); print(bad({ imports: [im(1, FUNC, 4, 1)] }, { m: { x: table } })); print(bad({ imports: [im(1, FUNC, 4, 1)] }, { m: { x: wideTable } }));
const body = (code, more = {}) => bad({ mems: [[4, 1], [0, 1]], tables: [[FUNC, 4, 1], [FUNC, 0, 1]], funcs: [['f', 2, [], code]], ...more });
for (const code of [[i32(0), at(0x2D, 0)], [s64(0), at(0x2D, 1)], [s64(0), at(0x2D, 2)], [s64(0), i32(0), at(0x2D, 0)], [i32(1), 0x40, 0], [0x3F, 0], [0x3F, 1], [0x3F, 2], [s64(0), i32(0), i32(0), fc(10, 0, 1), i32(0)], [s64(0), i32(0), s64(0), fc(10, 0, 1), i32(0)], [i32(0), 0x25, 0, 0xD1], [fc(16, 0)], [i32(0), 0x11, 2, 0], [s64(0), 0x11, 2, 0], [i32(0), 0x2D, 0x40, 1, 0x80, 0x80, 0x80, 0x80, 0x10], [s64(0), 0x2D, 0x40, 0, 0x80, 0x80, 0x80, 0x80, 0x10]]) print(/type/.test(body(code)) ? 'of another type' : body(code));
print(body([i32(0)], { data: [[0, ...s64(-1), 0x0B, 1, 65]] })); print(body([i32(0)], { data: [[0, ...s64(65536), 0x0B, 1, 65]] })); print(body([i32(0)], { data: [[2, 2, ...i32(0), 0x0B, 1, 65]] })); print(body([i32(0)], { elems: [[0, ...s64(1), 0x0B, 1, 0]] })); print(body([i32(0)], { elems: [[0, ...s64(-1), 0x0B, 0]] }));
