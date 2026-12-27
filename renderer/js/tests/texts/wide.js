// Functions with more of everything than a frame has cells. Each line it prints is what Chrome 159.0.8154.112 prints.
const list = (n, f, by = ',') => Array.from({ length: n }, (_, i) => f(i)).join(by);
const run = (text, ...given) => { try { return new Function(text)(...given); } catch (e) { return String(e); } };
const show = (name, v) => print(name + ' ' + (typeof v === 'object' ? JSON.stringify(v).slice(0, 90) : v));
// Values that wait: sums, literals in literals, calls in calls.
let t = '1'; for (let i = 0; i < 400; i++) t = `(o.x + ${t})`; show('sum', run(`let o = { x: 2 }; return ${t}`));
t = 'v'; for (let i = 0; i < 8; i++) t = `{ ${list(50, j => `k${j}: ${i * j}`)}, d: ${t}, e: v }`;
show('objects', run(`let v = 7, o = ${t}, n = 0; while (o.d) { n += o.k49 + o.e; o = o.d; } return n`));
t = 'n++'; for (let i = 0; i < 9; i++) t = `f(${list(40, j => 'n++')}, ${t}, n++)`;
show('calls', run(`let n = 0, f = (...a) => a.reduce((x, y) => (x * 31 + y) % 1000003, 5); return [${t}, n]`));
t = 'x'; for (let i = 0; i < 100; i++) t = `[a, ${t}, i++]`;
show('arrays', run(`let i = 0, a = 1, x = 3, v = ${t}, n = 0; while (v.length) { n += v[0] * v[2]; v = v[1]; } return n`));
t = 'o'; for (let i = 0; i < 90; i++) t = `(o.x + (o?.p?.q.f(${t}, 1).g(o.x)))`;
show('chains', run(`let o = { x: 1, p: { q: { f(a, b) { return { g: c => +a + b + c || 0 } } } } }; return ${t}`));
t = '1'; for (let i = 0; i < 90; i++) t = `(o.x + (${i % 3 ? 'o' : 'z'}?.p.q.f(o.x, ${t}, o?.no?.a[${t.length > 5000 ? 1 : t}]) ?? 4))`;
show('ends', run(`let z, o = { x: 1, p: { q: { f: (a, b, c) => a + b + (c === undefined) } } }; return ${t}`));
t = 'yield 1'; for (let i = 0; i < 200; i++) t = `(o.x + (${t}))`;
show('yield', run(`function* g(o) { try { for (const q of [1, 2]) { let r = ${t}; yield r } } finally { yield 'end' } }
  const a = g({ x: 1 }), out = [a.next().value, a.next(5).value, a.next().value]; out.push(a.return(9).value, a.next().value); return out`));
// What is thrown and caught, and iterators that are closed.
t = 'f(i)'; for (let i = 0; i < 200; i++) t = `(o.x + (${t}))`;
show('throws', run(`let log = [], o = { x: 1 }, f = i => { if (i > 1) throw i; return i };
  const it = { [Symbol.iterator]() { let i = 0; return { next: () => ({ value: i++ }), return() { log.push('closed'); return {} } } } };
  for (const a of [1, 2]) { let kept = a * 100; try { for (const i of it) { let own = i + kept; log.push(${t} + own); } } catch (e) { log.push('caught ' + e, kept); } finally { log.push(a) } }
  return log`));
t = 'v = [...p, 9]'; for (let i = 0; i < 80; i++) t = `[a${i}, x.y, b = (${t})] = p`;
show('assigns', run(`let v, b, ${list(80, i => 'a' + i)}, x = {}, p = [1, 2]; ${t}; return [a0, a79, x.y, v, b]`));
t = 'z'; for (let i = 0; i < 90; i++) t = `{ a: [q${i}, ${t} = [${i}]] = [1, 'd'] }`;
show('patterns', run(`let { ${t.slice(1, -1)} } = {}; return [q0, q89, z]`));
// Statements in statements.
t = 'n += i; if (n % 5 === 0) { n++; continue out; } if (n > 60) return [n, i, deep, last];'; for (let i = 0; i < 70; i++) t = i % 7 === 3 ? `try { ${t} } finally { last++; }` : i % 7 === 5 ? `switch (i) { case 99: break; default: { let s = i; deep = s; ${t} } }` : `{ const j = i; for (const i of [j + 1]) { ${t} } }`;
show('nested', run(`let n = 0, last = 0, deep, i = 0; out: for (const i of [1, 2, 3]) { ${t} } return 'none ' + n + ' ' + last`));
t = 'throw i;'; for (let i = 0; i < 70; i++) t = i % 2 ? `for (const i of it) { ${t} }` : `try { ${t} } catch (e) { n++; throw e + i; }`;
show('rethrows', run(`let n = 0, closed = 0, i = 1; const it = { [Symbol.iterator]: () => ({ next: () => ({ value: 1 }), return() { closed++; return {} } }) }; try { ${t} } catch (e) { return [n, closed, e] }`));
t = 'break;'; for (let i = 0; i < 60; i++) t = `for (const x of it) { try { ${t} } catch { n = 'inner'; } break; }`;
show('leaves', run(`let n = 0; const it = { [Symbol.iterator]: () => ({ next: () => ({ value: 1 }), return() { n++; return {} } }) }; ${t} return n`));
// A throw of an iterator that is closed is none of the block that is left.
show('close', run(`const it = { [Symbol.iterator]: () => ({ next: () => ({ value: 1 }), return() { throw 'shut' } }) }, log = [];
  try { for (const x of it) { try { break } catch (e) { log.push('in ' + e) } finally { log.push('f') } } } catch (e) { log.push('out ' + e) }
  try { for (const x of it) { try { return 1 } catch (e) { log.push('in ' + e) } } } catch (e) { log.push('out ' + e) }
  try { for (const x of it) { for (const y of it) { try { continue } catch (e) { log.push('in ' + e) } finally { break } } } } catch (e) { log.push('out ' + e) }
  return log`));
// Bindings, parameters and arguments.
show('names', run(`${list(300, i => `let v${i} = ${i};`, ' ')} return v0 + v95 + v96 + v299 + (() => v298)()`));
show('consts', run(`{ ${list(300, i => `const v${i} = ${i};`, ' ')} v7 + v299; try { v299 = 1 } catch (e) { return e.message } }`));
const names = list(300, i => 'p' + i), values = list(300, i => i);
show('parameters', run(`return (function (${names}) { p299 += 1; return [arguments.length, arguments[299], p0, p31, p32, p298, p299] })(${values})`));
show('strict', run(`return (function (${names}) { 'use strict'; p299 += 1; return [arguments[299], p32, p299] })(${values})`));
show('few', run(`return (function (${names}) { arguments[40] = 'x'; return [arguments.length, p31, p32, p33, p299 === undefined, p40 === undefined] })(${list(33, i => i)})`));
show('defaults', run(`return ((${list(300, i => `p${i} = ${i ? 'p' + (i - 1) + ' + 1' : 0}`)}) => [p31, p32, p299])(undefined, 5)`));
show('rest', run(`return (function (${names}, ...r) { return [p299, r, arguments.length] })(${values}, 'a', 'b')`));
show('rest of none', run(`return (function (${names}, [a, b = 2] = [1], { c, ...d }, ...r) { return [p40, a, b, c, d, r] })(...Array(301), { c: 1, d: 2, e: 3 })`));
show('same', run(`return (function (p, ${names}, p, p32) { return [p, p32, arguments[33]] ; function p3() {} })('a', ${values}, 'z', 'y')`));
show('hoisted', run(`return (function (${names}) { return [typeof p3, typeof p200, p201]; function p200() {} function p3() {} })(${values})`));
show('length', run(`return [(function (${names}) {}).length, (function (${list(40, i => 'p' + i)}, q = 1, r) {}).length]`));
show('generator', run(`return [...(function* (${names}) { yield p299; yield p32 })(${values})]`));
show('many', run(`return Math.max(${list(5000, i => i)})`));
show('tag', run(`let i = 0; return ((s, ...v) => [s.length, v.length, v[69], v[0], this === undefined])\`${list(70, i => 'a${i++}', '')}\``));
show('rest keys', run(`let o = { ${list(300, i => `k${i}: ${i}`)}, z: 1, [Symbol.iterator]: 2 }, { ${list(300, i => i % 9 ? `k${i}: a${i}` : `['k' + ${i}]: a${i}`)}, ...r } = o; return [r, a0, a299, Object.getOwnPropertySymbols(r).length]`));
show('class', run(`let n = 0; class A { ${list(300, i => `#p${i} = n++; get g${i}() { return this.#p${i} }`, '; ')} static s = 5; } let a = new A; return [a.g0, a.g299, A.s, n]`));
t = 'null'; for (let i = 0; i < 60; i++) t = `class C${i} extends (n++, ${t}) { static [\`k\${n++}\`] = ${i} }`;
show('classes', run(`let n = 0, C = ${t}, m = 0; while (C.name) { m += C['k' + (n - 60 + 59 - m)] !== undefined; C = Object.getPrototypeOf(C); } return [n, m]`));
t = ''; for (let i = 0; i < 300; i++) t += `case ${i}: { let c = ${i}; if (v === c) { r.push(c); break } }\n`;
show('switch', run(`let r = []; for (const v of [0, 150, 299, 300]) switch (v) { ${t} default: r.push('d') } return r`));
show('template', run(`let v = 1; return \`${list(400, i => '${v + ' + i + '}', '')}\`.length`));
show('eval', run(`${list(200, i => `var w${i} = ${i};`, ' ')} let q = 5; return ${'(q + '.repeat(100)}eval('w199 + q')${')'.repeat(100)}`));
show('super', run(`class A { constructor(...a) { this.a = a.length } m(...a) { return a.length } } class B extends A { constructor() { ${'0, ('.repeat(1)}super(${values})) } m() { return super.m(${list(64, i => 'super.m(' + i + ')')}) + this.a } } return new B().m()`));
new Function(names, `return (async () => { for await (const a of [p1, p299]) print('async ' + (${'(await 1) + ('.repeat(90)}a${')'.repeat(90)})); })()`)(...Array(300).keys());
