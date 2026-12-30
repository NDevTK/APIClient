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
