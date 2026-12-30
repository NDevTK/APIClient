// What an expression reads of a variable before another part of it writes that.
const says = (...all) => print(all.map((v) => (typeof v === 'bigint' ? v + 'n' : String(v))).join(' '));
function ofCells() {
  let x = 1;
  x += (x = 10, 5);
  says(x);
  x = 1;
  x = x++ + x++;
  says(x);
  x = x++;
  says(x, x--, x, ++x, x);
  const add = (a, b, c) => a * 100 + b * 10 + c;
  says(add(x++, x, ++x), add(x, --x, x--));
  let big = 5n;
  says(big++, big, --big, big *= 3n);
  let text = '7';
  says(text++, text, (text = 'a', text += 1), --text);
}
ofCells();
function ofObjects() {
  let asked = 0;
  let v = { valueOf() { asked++; return 41; } };
  const was = v++;
  says(was, v, asked);
  v = { valueOf() { throw 'refused'; } };
  const kept = v;
  try { ++v; } catch (thrown) { says(thrown, v === kept); }
  try { v += 1; } catch (thrown) { says(thrown, v === kept); }
  try { v = Symbol(); v--; } catch (thrown) { says(thrown.message, typeof v); }
  const has = { n: 1.5 }, list = [3];
  has.n++, list[0]--, has.n *= 2;
  says(has.n, list[0], has.n--, ++list[0], has.m += 1);
}
ofObjects();
function ofLiterals(a) {
  return [void 0 === a, null == a, -1 === a, 0 > a, 3 <= a, 'x' === a, !0 === a, 1 != a, NaN === a, -0 === a, 2 * a, 6 & a, 1 | a, 5 - a].join();
}
[undefined, null, -1, 0, 3, 3.5, 'x', '3', true, [3], 1e20].forEach((a) => says(ofLiterals(a)));
says(2n * 3n, ((a) => { try { return 2 * a; } catch (e) { return e.message; } })(3n));
function ofCases(v) {
  switch (v) { case 1: return 'one'; case -1: return 'less'; case 'a': return 'text'; case void 0: return 'none'; case !1: return 'no'; case null: return 'null'; default: return 'other'; }
}
says([1, 1.0, -1, 'a', ['a'].join(), undefined, false, null, 0, '1', NaN].map(ofCases));
function ofThis() {
  'use strict';
  const own = function () { return this; }, of = { own, get got() { return this === of ? own : null; } };
  says(own(), of.own() === of, of?.own() === of, (0, of.own)(), of.got() === of, own?.(), [own][0]() instanceof Array);
  let from = of;
  says(from.own(from = null) === of, from);
}
ofThis();
const units = 'caf\u00e9 \u4e16\ud83d\ude00', cut = ('0123456789'.repeat(9) + units).slice(80);
says([...units].length, units[3] === '\u00e9', cut.charAt(3), cut[13], cut.charCodeAt(16), cut.charCodeAt(99), cut[99], String.fromCharCode(233) === units[3], units.split('').indexOf('f'));
const long = Array.from({ length: 200 }, (_, i) => i), holes = long.slice(0, 130);
delete holes[100];
const both = [].concat(long, holes, 'end');
says(both.length, both[199], both[200], 300 in both, both[329], both[330], long.slice(10, 150).length, long.slice(-3), holes.slice(90, 110).indexOf(undefined), holes.slice(99, 102).length);
const bytes = new Uint8Array(4), wide = new Float32Array(2), bigs = new BigInt64Array(1);
bytes[0] = 257, bytes[1] = -1, bytes[2] = 2.9, bytes[4] = 9, wide[0] = 1.1, bigs[0] = 5n;
says(bytes, bytes[4], bytes[-1], wide[0] === Math.fround(1.1), bigs[0], ((a) => { try { a[0] = 1; } catch (e) { return e.message; } })(bigs));
const pair = (n, last) => { let a = '', b = ''; for (let i = 0; i < n; i++) a += 'abcdefg' + i % 10, b += 'abcdef'; b = a.slice(0, -1) + last; return [a, b]; };
says([40, 100, 200, 3000, 20000].map((n) => { const [a, b] = pair(n, String((n - 1) % 10)), [c, d] = pair(n, 'x'); return [a === b, a == b, a !== b, c === d, c != d, a < d, a.slice(3) === b.slice(3), a.slice(3) === b.slice(2, -1)].map(Number).join(''); }));
const deep = [0, 1, 2, 3, 4, 5].reduce((above, i) => { const o = Object.create(above); for (let k = 0; k < (i % 2 ? 1 : 80); k++) o['k' + i + '_' + k] = i * 100 + k; return o; }, null);
const reads = (o) => { const all = []; for (let turn = 0; turn < 3; turn++) all.push(o.k0_79, o['k2_' + turn], o.k4_1, o.k5_0, o.none, o.k3_0); return all.join(); };
says(reads(deep));
const above = Object.getPrototypeOf(Object.getPrototypeOf(deep));
above.none = 'now'; above.k0_79 = 'nearer'; delete above.k3_0;
Object.defineProperty(Object.getPrototypeOf(deep), 'k4_1', { get() { return 'asked ' + (this === deep); } });
says(reads(deep));
says(Object.keys(Object.assign([1, 2], { a: 1, b: 2 })), Object.keys(function () {}), Object.keys('ab'), Reflect.ownKeys([1]), Reflect.ownKeys(Object.assign(() => 1, { z: 1 })));
says([NaN, 1, 'a', , null].includes(NaN), [NaN].indexOf(NaN), [, 1].includes(undefined), [, 1].indexOf(undefined), [1, 2, 1].lastIndexOf(1), [1, 2, 1].indexOf(1, 1), Array(100).fill('ab').concat('ab' + 1).indexOf('ab1'), [1n, 2n].indexOf(2n));
const frozen = Object.freeze([1, 2, 3]);
says(Object.freeze([]).concat(frozen, [[4]], 5), frozen.concat(frozen).length, Object.isFrozen(frozen.concat()), frozen.slice(1), frozen.map((v) => v * 2), Object.isFrozen(frozen.map(String)));
const walks = (how, does) => { const list = [1, 2, , 4, 5], seen = []; let made; try { made = list[how]((v, i, all) => { seen.push(i + ':' + v); return does(v, i, all, list); }); } catch (e) { made = e; } return seen.join() + ' ' + made + ' ' + (Array.isArray(made) ? made.length + '' + (2 in made) : ''); };
for (const how of ['forEach', 'map', 'filter', 'some', 'every']) {
  says(how, walks(how, (v) => v % 2), walks(how, (v, i, all) => { if (i === 0) all.push(6), all[1] = 'two'; return v; }));
  says(how, walks(how, (v, i, all) => { if (i === 1) all.length = 4; return 1; }), walks(how, (v, i, all) => { if (i === 0) delete all[3]; return true; }), walks(how, (v, i) => { if (i === 3) throw 'thrown'; return i; }));
}
class Own extends Array {}
says(new Own(1, 2, 3).map((v) => v) instanceof Own, [1].map((v) => v) instanceof Own, Own.from([1, 2]).concat([3]) instanceof Own);
const other = [1, 2]; other.constructor = { [Symbol.species]: function (n) { this.made = n; } };
says(JSON.stringify(other.map((v) => v + 1)), JSON.stringify(other.concat([3])), Array(3).map((v) => 1).length, 0 in Array(3).map((v) => 1));
says([typeof null, typeof undefined, typeof says, typeof 1n, typeof Symbol(), typeof {}, typeof 'a', typeof 1, typeof true, typeof frozen, typeof nowhere]);
