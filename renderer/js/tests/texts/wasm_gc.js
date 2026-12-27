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
const make = ({ types, imports = [], funcs = [], tables = [], globals = [], elems = [], data = [] }) => new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0,
  ...section(1, types), ...section(2, imports), ...section(3, funcs.map((of) => u(of[1]))), ...section(4, tables), ...section(6, globals),
  ...section(7, funcs.map((of, i) => of[0] && [...name(of[0]), 0, ...u(i + imports.length)]).filter((of) => of)), ...section(9, elems), ...(data.length ? [12, 1, data.length] : []),
  ...section(10, funcs.map(([, , locals, body]) => { const code = [...vec(locals.map((t) => [1, ...[t].flat()])), ...body.flat(Infinity), 0x0B]; return [...u(code.length), ...code]; })), ...section(11, data)]);
const tries = (what) => { try { return what(); } catch (e) { return `${e.name}: ${e.message}`; } };
const run = (of, imports) => new WebAssembly.Instance(new WebAssembly.Module(make(of)), imports).exports;

// Structures: fields of every kind, packed ones with and without their sign, and a null.
let e = run({ types: [struct(f(I8), f(I16), f(I32, 0), f(I64), f(F64), f([0x63, 0x00]), f(F32), f(V)), func([I32, I64, F64], [ref(0)]), func([nul(0)], [I32]), func([nul(0)], [I64]), func([nul(0)], [F64]), func([nul(0), I32], []), func([], [ref(0)]), func([nul(0)], [nul(0)])], funcs: [
  ['make', 1, [], [get(0), get(0), get(0), get(1), get(2), 0xD0, 0, 0x43, 0, 0, 0xC0, 0x3F, get(1), 0xFD, 18, gc(0, 0)]],
  ...[['u8', 4, 0], ['s8', 3, 0], ['u16', 4, 1], ['s16', 3, 1], ['i32', 2, 2]].map(([n, op, k]) => [n, 2, [], [get(0), gc(op, 0, k)]]),
  ['i64', 3, [], [get(0), gc(2, 0, 3)]], ['f64', 4, [], [get(0), gc(2, 0, 4)]],
  ['set', 5, [], [get(0), get(1), gc(5, 0, 0)]], ['none', 6, [], [gc(1, 0)]],
  ['lane', 3, [], [get(0), gc(2, 0, 7), 0xFD, 29, 1]], ['own', 7, [], [get(0), get(0), gc(5, 0, 5), get(0), gc(2, 0, 5)]]] });
const o = e.make(-2, -5n, 0.1);
print(e.u8(o), e.s8(o), e.u16(o), e.s16(o), e.i32(o), e.i64(o), e.f64(o), e.lane(o));
e.set(o, 511); print(e.u8(o), e.s8(o), typeof o, Object.getPrototypeOf(o), Object.isExtensible(o), o.x, Object.keys(o).length);
print(e.u8(e.none()), e.i64(e.none()), e.own(o) === o, e.make(1, 1n, 1) === o);
print(tries(() => e.u8(null)), '|', tries(() => e.u8({})), '|', tries(() => e.make(1, 1, 1)));

// Arrays of numbers and references, from data and elements, copied and filled.
e = run({ types: [array(f(I8)), array(f(I64)), rec(array(f([0x63, 0x03])), func([], [I32])), func([I32, I32], [ref(0)]), func([nul(0), I32], [I32]), func([nul(0), I32, I32], []), func([ref(ARRAY - 128)], [I32]), func([I32, I64], [ref(1)]), func([nul(1), I32], [I64]), func([I32], [ref(2)]), func([nul(2), I32], [I32]), func([nul(0), I32, I32, I32], [])],
  funcs: [['one', 3, [], [i32(1)]], ['two', 3, [], [i32(2)]],
    ['of_data', 4, [], [get(0), get(1), gc(9, 0, 0)]], ['get', 5, [], [get(0), get(1), gc(13, 0)]], ['signed', 5, [], [get(0), get(1), gc(12, 0)]], ['set', 6, [], [get(0), get(1), get(2), gc(14, 0)]],
    ['length', 7, [], [get(0), gc(15)]], ['wide', 8, [], [get(1), get(0), gc(6, 1)]], ['wide_at', 9, [], [get(0), get(1), gc(11, 1)]], ['of_functions', 10, [], [i32(0), get(0), gc(10, 2, 0)]],
    ['calls', 11, [], [get(0), get(1), gc(11, 2), 0x14, 3]], ['fill', 12, [], [get(0), get(1), get(2), get(3), gc(16, 0)]], ['copy', 12, [], [get(0), get(1), get(0), get(2), get(3), gc(17, 0, 0)]], ['init', 12, [], [get(0), get(1), get(2), get(3), gc(18, 0, 0)]],
    ['fixed', 10, [], [0xD2, 1, 0xD2, 0, 0xD2, 1, gc(8, 2, 3)]]],
  elems: [[5, ...nul(3), ...vec([0, 1, 0].map((i) => [0xD2, i, 0x0B]))]], data: [[1, ...vec([1, 2, 3, 4, 250, 6, 7].map((b) => [b]))]] });
let a = e.of_data(1, 6); const row = () => Array.from({ length: e.length(a) }, (_, i) => e.get(a, i)).join();
print(row(), e.signed(a, 3), tries(() => e.get(a, 6)), tries(() => e.of_data(3, 5)), tries(() => e.get(null, 0)));
e.set(a, 0, 300); e.fill(a, 1, 9, 2); print(row()); e.copy(a, 1, 0, 5); print(row()); e.copy(a, 0, 1, 5); print(row()); e.init(a, 2, 0, 3); print(row(), tries(() => e.copy(a, 2, 0, 5)));
a = e.wide(3, -7n); print(e.length(a), e.wide_at(a, 2), tries(() => e.wide(1 << 30, 1n)));
a = e.of_functions(3); print(e.length(a), e.calls(a, 0), e.calls(a, 1), e.calls(e.fixed(0), 0), tries(() => e.of_functions(4)));

// Types above others, casts, the branches on them, and numbers of 31 bits.
e = run({ types: [sub([], struct(f(I32))), sub([0], struct(f(I32), f(I32))), sub([0], struct(f(I32), f(F64))), func([I32], [ref(ANY - 128)]), func([nul(ANY - 128)], [I32]), func([nul(EQ - 128), nul(EQ - 128)], [I32]), func([I32], [ref(I31 - 128)]), func([nul(EXTERN - 128)], [nul(ANY - 128)]), func([nul(ANY - 128)], [nul(EXTERN - 128)])],
  funcs: [['a', 3, [], [get(0), gc(0, 0)]], ['b', 3, [], [get(0), i32(5), gc(0, 1)]], ['c', 3, [], [get(0), f64(1), gc(0, 2)]],
    ...[['is_a', 20, 0], ['is_b', 20, 1], ['may_a', 21, 0], ['is_eq', 20, EQ - 128], ['is_i31', 20, I31 - 128], ['is_struct', 20, STRUCT - 128], ['is_array', 20, ARRAY - 128], ['is_none', 21, NONE - 128]].map(([n, op, t]) => [n, 4, [], [get(0), gc(op, s(t))]]),
    ['cast', 4, [], [get(0), gc(22, 1), gc(2, 1, 1)]], ['same', 5, [], [get(0), get(1), 0xD3]], ['small', 6, [], [get(0), gc(28)]],
    ['signed', 4, [], [get(0), gc(23, s(I31 - 128)), gc(29)]], ['unsigned', 4, [], [get(0), gc(23, s(I31 - 128)), gc(30)]],
    ['branch', 4, [], [0x02, ...nul(1), get(0), gc(24, 3, 0, s(ANY - 128), 1), 0x1A, i32(-1), 0x0F, 0x0B, gc(2, 1, 1)]],
    ['branch_fail', 4, [], [0x02, ...nul(ANY - 128), get(0), gc(25, 1, 0, s(ANY - 128), 0), gc(2, 0, 0), 0x0F, 0x0B, 0x1A, i32(-1)]],
    ['branch_null', 4, [], [0x02, 0x40, i32(7), get(0), 0xD5, 1, 0x1A, 0x1A, 0x0B, i32(8)]], ['in', 7, [], [get(0), gc(26)]], ['out', 8, [], [get(0), gc(27)]]] });
const [A, B, C] = [e.a(1), e.b(2), e.c(3)], all = [A, B, C, null, 5, 1 << 30, 'x', {}, e.small(-1)];
for (const n of ['is_a', 'is_b', 'may_a', 'is_eq', 'is_i31', 'is_struct', 'is_array', 'is_none']) print(n, all.map((v) => e[n](v)).join(' '));
print(e.cast(B), tries(() => e.cast(A)), e.same(A, A), e.same(A, B), e.same(null, null), e.same(5, e.small(5)), tries(() => e.same('x', null)));
print(e.small(1 << 30), e.signed(e.small(-5)), e.unsigned(-5), e.unsigned(1073741823), tries(() => e.signed(null)), tries(() => e.signed(1.5)));
print(e.branch(B), e.branch(A), e.branch(1), tries(() => e.branch(null)), e.branch_fail(A), e.branch_fail(7), tries(() => e.branch_fail(null)));
print(e.in(5), e.in(5.5), e.in('t'), e.in(A) === A, e.out(A) === A, e.out(null), e.out(9));

// Globals and tables that expressions fill, groups that are one, and what is refused.
const list = rec(sub([], struct(f([0x63, 0x00]), f(I32))));
const shares = { types: [list, func([], [ref(0)]), func([nul(0)], [I32])], funcs: [['make', 1, [], [0xD0, 0, i32(4), gc(0, 0)]], ['read', 2, [], [get(0), gc(2, 0, 1)]]] };
const [one, two] = [run(shares), run({ ...shares, types: [func([I32], [I32]), ...shares.types].slice(1) })]; print(two.read(one.make()));
e = run({ types: [array(f(I32)), struct(f(ref(0), 0)), func([], [I32]), func([], [nul(0)])], globals: [[...ref(1), 0, i32(3), i32(4), gc(8, 0, 2), gc(0, 1), 0x0B].flat(), [...ref(I31 - 128), 0, i32(9), gc(28), 0x0B].flat()],
  tables: [[0x40, 0, ...nul(0), 0, 2, i32(8), gc(7, 0), 0x0B].flat()], elems: [[5, ...nul(0), ...vec([[i32(1), i32(2), gc(6, 0), 0x0B].flat()])]],
  funcs: [['sum', 2, [], [0x23, 0, gc(2, 1, 0), i32(0), gc(11, 0), 0x23, 0, gc(2, 1, 0), i32(1), gc(11, 0), 0x6A, 0x23, 1, gc(29), 0x6A]], ['count', 2, [], [i32(1), 0x25, 0, gc(15)]], ['from', 2, [], [i32(0), i32(0), i32(1), 0xFC, 12, 0, 0, i32(1), i32(0), i32(1), 0xFC, 12, 0, 0, i32(0), 0x25, 0, i32(1), 0x25, 0, 0xD3]]] });
print(e.sum(), e.count(), e.from());
for (const wrong of [{ types: [struct(f(I32)), sub([0], struct(f(I32)))] }, { types: [sub([], struct(f(I32))), sub([0], struct(f(I64)))] }, { types: [sub([1], struct())] }, { types: [struct(f(I32, 0)), func([nul(0)], [])], funcs: [['x', 1, [], [get(0), i32(1), gc(5, 0, 0)]]] },
  { types: [struct(f(I8)), func([nul(0)], [I32])], funcs: [['x', 1, [], [get(0), gc(2, 0, 0)]]] }, { types: [func([nul(5)], [])] }, { types: [struct(f(ref(EQ - 128))), func([], [])], funcs: [['x', 1, [], [gc(1, 0), 0x1A]]] }])
  print(tries(() => new WebAssembly.Module(make(wrong)) && 'made'));
const T = (types, p, ...body) => tries(() => new WebAssembly.Module(make({ types: [...types, func(p, [])], funcs: [['x', types.length, [], [...body, 0x1A]]], elems: [[1, 0, ...vec([[0]])]], data: [[1, ...vec([[1]])]] })) && 'made');
const S1 = struct(f(I32, 0)), A8 = array(f(I8)), AC = array(f(I32, 0)), A32 = array(f(I32)), AN = array(f(ref(EQ - 128))), AF = array(f(nul(FUNC - 128)));
print(T([S1], [nul(0)], get(0), gc(3, 0, 0)));
print(T([A8], [nul(0)], get(0), i32(0), gc(11, 0)));
print(T([AC], [nul(0)], get(0), i32(0), gc(12, 0)));
print(T([AC], [nul(0)], get(0), i32(0), i32(0), gc(14, 0), i32(0)));
print(T([AC], [nul(0)], get(0), i32(0), i32(0), i32(0), gc(16, 0), i32(0)));
print(T([AC], [nul(0)], get(0), i32(0), get(0), i32(0), i32(0), gc(17, 0, 0), i32(0)));
print(T([A32, A8], [nul(0), nul(1)], get(0), i32(0), get(1), i32(0), i32(0), gc(17, 0, 1), i32(0)));
print(T([AC], [nul(0)], get(0), i32(0), i32(0), i32(0), gc(18, 0, 0), i32(0)));
print(T([AN], [], i32(0), gc(7, 0)));
print(T([AN], [], i32(0), i32(0), gc(9, 0, 0)));
print(T([AN], [], i32(0), i32(0), gc(10, 0, 0)));
print(T([AF], [], i32(0), i32(0), gc(9, 0, 0)));
print(T([AF], [], i32(0), i32(0), gc(10, 0, 1)));
print(T([AF], [], i32(0), i32(0), gc(9, 0, 1)));
print(T([S1], [], gc(1, 1)));
print(T([S1], [], gc(7, 0)));
print(T([S1], [nul(0)], get(0), gc(2, 0, 1)));
print(T([S1], [], 0xD0, 9));
print(T([], [], 0x00, 0xD4, 0x45).slice(0, 12), T([], [], 0x00, 0xD4, i32(0), 0x1B).slice(0, 12), T([], [], 0x00, 0x45));
