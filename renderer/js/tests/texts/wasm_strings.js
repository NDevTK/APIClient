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
const make = ({ types, imports = [], funcs = [], tables = [], globals = [], elems = [], data = [], base = imports.length }) => new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0,
  ...section(1, types), ...section(2, imports), ...section(3, funcs.map((of) => u(of[1]))), ...section(4, tables), ...section(6, globals),
  ...section(7, funcs.map((of, i) => of[0] && [...name(of[0]), 0, ...u(i + base)]).filter((of) => of)), ...section(9, elems), ...(data.length ? [12, 1, data.length] : []),
  ...section(10, funcs.map(([, , locals, body]) => { const code = [...vec(locals.map((t) => [1, ...[t].flat()])), ...body.flat(Infinity), 0x0B]; return [...u(code.length), ...code]; })), ...section(11, data)]);
const tries = (what) => { try { return what(); } catch (e) { return `${e.name}: ${e.message}`; } };
const run = (of, imports) => new WebAssembly.Instance(new WebAssembly.Module(make(of)), imports).exports;


// The builtins that a module may name where its options say so, and texts as constants.
const E = [0x6F], RE = [0x64, 0x6F], STR = 'wasm:js-string', B = { builtins: ['js-string'] };
const types = [array(f(I16)), func([E], [RE]), func([E], [I32]), func([nul(0), I32, I32], [RE]), func([E, nul(0), I32], [I32]), func([I32], [RE]), func([E, I32], [I32]), func([E, E], [RE]), func([E, I32, I32], [RE]), func([E, E], [I32]), func([I32], [nul(0)]), func([nul(0), I32], [I32]), func([nul(0), I32, I32], [])];
const all = [['cast', 1], ['test', 2], ['fromCharCodeArray', 3], ['intoCharCodeArray', 4], ['fromCharCode', 5], ['fromCodePoint', 5], ['charCodeAt', 6], ['codePointAt', 6], ['length', 2], ['concat', 7], ['substring', 8], ['equals', 9], ['compare', 9]];
const imp = ([n, t], from = STR) => [...name(from), ...name(n), 0, ...u(t)];
const bytes = make({ types, imports: all.map((of) => imp(of)), funcs: [
  ...all.map(([n, t], i) => [n, t, [], [...Array([0, 1, 1, 3, 3, 1, 2, 2, 3, 2][t] || 1).keys()].map(get).concat(call(i))]),
  ['array', 10, [], [get(0), gc(7, 0)]], ['at', 11, [], [get(0), get(1), gc(13, 0)]], ['put', 12, [], [get(0), get(1), get(2), gc(14, 0)]]] });
const mod = new WebAssembly.Module(bytes, B), x = new WebAssembly.Instance(mod, {}).exports;
print(JSON.stringify(WebAssembly.Module.imports(mod)), WebAssembly.Module.imports(new WebAssembly.Module(bytes)).length, WebAssembly.validate(bytes, B), Object.keys(x).join());
const odd = [null, undefined, 1, {}, 'a', 'aß€\u{1F600}b', new String('x')];
print('cast', ...odd.map((v) => tries(() => x.cast(v)))); print('test', ...odd.map((v) => x.test(v))); print('length', ...odd.map((v) => tries(() => x.length(v))));
print('equals', ...odd.map((v) => tries(() => x.equals(v, 'a'))), ...odd.map((v) => tries(() => x.equals('a', v))), x.equals(null, null), x.equals('ab', 'a' + 'b'));
print('compare', ...odd.map((v) => tries(() => x.compare(v, 'a'))), tries(() => x.compare('a', null)), x.compare('a', 'b'), x.compare('b', 'a'), x.compare('\uFFFF', '\u{1F600}'), x.compare('', ''));
print('concat', ...odd.map((v) => tries(() => x.concat(v, 'z'))), tries(() => x.concat('a', null)), tries(() => x.concat('a', 1)));
const T = 'aß€\u{1F600}b';
print('at', ...[0, 1, 2, 3, 4, 5, 6, -1].map((i) => tries(() => x.charCodeAt(T, i)))); print('point', ...[0, 1, 2, 3, 4, 5, 6, -1].map((i) => tries(() => x.codePointAt(T, i)))); print(tries(() => x.charCodeAt(null, 0)), tries(() => x.charCodeAt(1, 0)), tries(() => x.codePointAt(undefined, 0)));
print('sub', ...[[0, 3], [2, 1], [1, 99], [5, 6], [6, 7], [7, 7], [-1, 3], [0, -1], [3, 4]].map(([a, b]) => JSON.stringify(tries(() => x.substring(T, a, b)))), tries(() => x.substring(null, 0, 1)), tries(() => x.substring({}, 0, 1)));
print('code', ...[0, 65, 0x10000 + 66, -1, 0xD800].map((c) => JSON.stringify(x.fromCharCode(c))), ...[65, 0x1F600, 0x10FFFF, 0x110000, -1, 0xD800].map((c) => JSON.stringify(tries(() => x.fromCodePoint(c)))));
const a = x.array(8); print('into', x.intoCharCodeArray(T, a, 1), ...[0, 1, 2, 3, 4, 5, 6, 7].map((i) => x.at(a, i)), tries(() => x.intoCharCodeArray(T, a, 3)), tries(() => x.intoCharCodeArray(T, a, -1)), tries(() => x.intoCharCodeArray('', a, 8)), tries(() => x.intoCharCodeArray('', a, 9)), tries(() => x.intoCharCodeArray(null, a, 0)), tries(() => x.intoCharCodeArray(5, a, 0)), tries(() => x.intoCharCodeArray('a', null, 0)), tries(() => x.intoCharCodeArray(null, null, 0)));
print('from', ...[[1, 7], [0, 8], [2, 2], [8, 8], [3, 2], [0, 9], [-1, 3], [0, -1]].map(([p, q]) => JSON.stringify(tries(() => x.fromCharCodeArray(a, p, q)))), tries(() => x.fromCharCodeArray(null, 0, 0)));
const made = (options, imports, given, more = {}) => tries(() => { const m = new WebAssembly.Module(make({ types, imports, ...more }), options); const r = tries(() => { new WebAssembly.Instance(m, given); return 'ok'; }); return JSON.stringify(WebAssembly.Module.imports(m)) + ' ' + r; });
print(made(B, [imp(['length', 1])])); print(made(B, [imp(['cast', 2])])); print(made(B, [imp(['nope', 1])], { [STR]: { nope() {} } })); print(made(B, [imp(['nope', 1])], {})); print(made({}, [imp(['cast', 1])], { [STR]: { cast() {} } })); print(made(B, [[...name(STR), ...name('length'), 3, 0x6F, 0]], { [STR]: {} }));
print(made({ builtins: ['js-string', 'js-string'] }, [])); print(made({ builtins: ['other'] }, [])); print(made({ builtins: 1 }, [])); print(made({ builtins: {} }, [])); print(made({ builtins: null }, [])); print(made(1, [])); print(made(null, [])); print(made({ importedStringConstants: null }, [])); print(made({ get builtins() { throw 'got' } }, [])); print(made({ builtins: [{ toString() { return 'js-string' } }] }, [imp(['cast', 1])]));
{ const log = []; const o = new Proxy({ builtins: [], importedStringConstants: 's' }, { get(o, k) { log.push(String(k)); return o[k]; }, has(o, k) { log.push('has ' + String(k)); return k in o; } }); made(o, []); print(log); }
const g = (n, t, m = 0, from = 's') => [...name(from), ...name(n), 3, ...t, m];
const S = { importedStringConstants: 's' };
const enc = (t) => vec([...unescape(encodeURIComponent(t))].map((c) => [c.charCodeAt(0)]));
{ const m = make({ base: 0, types: [func([], [E]), func([], [RE])], imports: [[...name('s'), ...enc('hé€'), 3, ...E, 0], g('two', RE), [...name('s'), ...enc(''), 3, ...E, 0]], funcs: [['one', 0, [], [0x23, 0]], ['two', 1, [], [0x23, 1]], ['none', 0, [], [0x23, 2]]] });
  const w = new WebAssembly.Module(m, S), y = new WebAssembly.Instance(w).exports; print(JSON.stringify([y.one(), y.two(), y.none()]), JSON.stringify(WebAssembly.Module.imports(w)), JSON.stringify(WebAssembly.Module.imports(new WebAssembly.Module(m)).map((i) => i.name)), tries(() => new WebAssembly.Instance(w, 1)) instanceof WebAssembly.Instance); }
print(made(S, [g('q', [I32])], {})); print(made(S, [g('q', E, 1)], {})); print(made(S, [[...name('s'), ...name('q'), 0, 1]], {})); print(made(S, [g('q', [0x6E])], {})); print(made(S, [g('q', RE, 0, 'other')], {})); print(made(S, [g('q', RE, 0, 'other')], { other: { q: 'v' } })); print(made({ importedStringConstants: STR, ...B }, [imp(['cast', 1])])); print(made({ importedStringConstants: 5 }, [g('q', E, 0, '5')])); print(made({ importedStringConstants: '' }, [g('q', E, 0, '')]));
{ const m = new WebAssembly.Module(make({ types, imports: [imp(['length', 2]), imp(['concat', 7])], funcs: [], }).slice(), B); print(JSON.stringify(WebAssembly.Module.exports(m))); }
{ const b = make({ types, imports: [imp(['length', 2])], funcs: [['r', 2, [], [get(0), call(0)]]] }); const at = [...b]; const i = at.lastIndexOf(0x72); const y = new WebAssembly.Instance(new WebAssembly.Module(b, B)).exports; print(y.r('abc'), y.r.name, y.r.length); }
{ const head = make({ types, imports: [imp(['length', 2]), imp(['substring', 8]), imp(['concat', 7])] }); const exp = section(7, [['len', 0], ['sub', 1], ['cat', 2]].map(([n, i]) => [...name(n), 0, i])); const y = new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array([...head, ...exp]), B)).exports;
  print(y.len.name, y.len.length, y.len('abc'), y.sub('abcdef', 1, '3'), y.sub.name, tries(() => y.len(1)), y.cat('a', 'b'), y.len === y.len, String(y.len), Object.getPrototypeOf(y.len) === Function.prototype, tries(() => new y.len()));
  const z = new WebAssembly.Instance(new WebAssembly.Module(make({ types, imports: [imp(['length', 2], 'm')], funcs: [['r', 2, [], [get(0), call(0)]]] })), { m: { length: y.len } }).exports; print(z.r('four'), tries(() => z.r(4)));
  let long = 'x'.repeat(5000) + '\u0100'; long += long; long += long; print(y.len(long), y.sub(long, 4999, 5003), x.charCodeAt(long, 20003), x.equals(long, long.slice(0)), x.compare(long, long + 'a'), y.len(y.cat(long, long))); }
