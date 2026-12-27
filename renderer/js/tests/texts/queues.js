// What taking elements out of an array and putting others in does, of an array that is nothing but its elements and of any other.
var show = a => '[' + Array.from({ length: a.length }, (_, i) => i in a ? String(a[i]) : '-').join() + ']' + a.length;
var like = a => { var o = { length: a.length }; for (var i in a) o[i] = a[i]; return o; };
var seed = 7, next = n => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
var wrong = 0, done = 0;
for (var round = 0; round < 12; round++) {
  // The object is given each element by the steps of the standard.
  var a = [], o;
  for (var i = next(90); i > 0; i--) a.push(next(100));
  if (round % 3 == 0 && a.length) delete a[next(a.length)];
  o = like(a);
  for (var j = 0; j < 40; j++) {
    var n = next(5), at = next(a.length + 3) - 2, count = next(6), items = Array.from({ length: next(4) }, () => next(100)), got, want;
    if (n == 0) got = String(a.shift()), want = String([].shift.call(o));
    else if (n == 1) got = a.unshift(...items), want = [].unshift.apply(o, items);
    else if (n == 2) got = show(a.splice(at, count, ...items)), want = show([].splice.call(o, at, count, ...items));
    else if (n == 3) got = show(a.splice(0, 1)), want = show([].splice.call(o, 0, 1));
    else got = a.push(...items), want = [].push.apply(o, items);
    done++;
    if (got !== want || show(a) !== show(o)) wrong++;
  }
}
print(done, wrong);

var says = (name, make) => { var said; try { said = make(); } catch (e) { said = e.name + ': ' + e.message; } print(name, said); };
says('empty', () => { var a = []; return a.shift() + show(a) + a.unshift() + show(a.splice(0, 1)) + show(a); });
says('hole first', () => { var a = [, 1, , 2]; return a.shift() + show(a) + show(a.splice(1, 1)) + show(a); });
says('hole last', () => { var a = [1, 2, , ,]; return a.shift() + show(a) + show(a.splice(0, 2)) + show(a); });
says('longer than its elements', () => { var a = [1]; a.length = 4; return a.shift() + show(a) + a.unshift(5, 6) + show(a) + show(a.splice(1, 3, 7)) + show(a); });
says('value above', () => { Array.prototype[1] = 'up'; try { var a = [1, , 3]; return a.shift() + show(a) + a.unshift(0) + show(a) + show(a.splice(0, 2)) + show(a); } finally { delete Array.prototype[1]; } });
says('getter above', () => { var log = '', first; Object.defineProperty(Object.prototype, 0, { get() { return 'got'; }, set(v) { log += v; }, configurable: true }); try { var a = [, 2]; first = a.shift(); return first + a.length + Object.hasOwn(a, 0) + log; } finally { delete Object.prototype[0]; } });
says('getter', () => { var a = [1, 2, 3]; Object.defineProperty(a, 1, { get() { return this.length; }, configurable: true }); return a.shift() + show(a); });
says('getter and setter', () => { var a = [1, 2, 3], log = []; Object.defineProperty(a, 1, { get() { return 'g'; }, set(v) { log.push(v); }, configurable: true }); return a.shift() + show(a) + log; });
says('not writable', () => { var a = [1, 2, 3]; Object.defineProperty(a, 0, { writable: false }); return a.shift(); });
says('not configurable', () => { var a = [1, 2, 3]; Object.defineProperty(a, 2, { configurable: false }); try { a.shift(); } catch (e) { return e.message + show(a); } });
says('frozen', () => Object.freeze([1, 2]).shift());
says('frozen, unshift', () => Object.freeze([1, 2]).unshift(1));
says('sealed', () => { var a = Object.seal([1, 2]); try { a.shift(); } catch (e) { return e.message + show(a); } });
says('sealed, unshift', () => { var a = Object.seal([1, 2]); try { a.unshift(0); } catch (e) { return e.message + show(a); } });
says('no more keys', () => { var a = Object.preventExtensions([1, 2]); try { a.unshift(0); } catch (e) { return e.message + show(a); } });
says('no more keys, shift', () => { var a = Object.preventExtensions([1, 2]); return a.shift() + show(a); });
says('length is fixed', () => { var a = Object.defineProperty([1, 2], 'length', { writable: false }); try { a.shift(); } catch (e) { return e.message + show(a); } });
says('a subclass', () => { class Q extends Array {} var a = Q.from([1, 2, 3]), b = a.splice(0, 2); return a.shift() + (b instanceof Q) + show(b) + show(a); });
says('itself for what is taken', () => { var a = [1, 2, 3, 4]; a.constructor = { [Symbol.species]: function () { return a; } }; var b = a.splice(1, 2); return (a === b) + show(a); });
says('a kept array for what is taken', () => { var k = [9, 9, 9], a = [1, 2, 3, 4]; a.constructor = { [Symbol.species]: function () { return k; } }; return show(a.splice(1, 2)) + show(k) + show(a); });
says('shorter by its species', () => { var a = [1, 2, 3, 4]; a.constructor = { get [Symbol.species]() { a.length = 1; return Array; } }; return show(a.splice(0, 2)) + show(a); });
says('shorter by an argument', () => { var a = [1, 2, 3, 4]; return show(a.splice(0, { valueOf() { a.length = 1; return 2; } }, 'x')) + show(a); });
says('a proxy', () => { var log = [], a = new Proxy([1, 2], { get(t, k, r) { log.push(String(k)); return Reflect.get(t, k, r); } }); return a.shift() + show(a).length + log.slice(0, 5); });
says('an iterator goes on', () => { var a = [1, 2, 3, 4, 5], out = []; for (var v of a) { out.push(v); if (v % 2) a.shift(); } return out; });
says('a queue', () => { var q = [], sum = 0; for (var i = 0; i < 300; i++) { q.push(i, i); sum += q.shift(); } return sum + ' ' + q.length + ' ' + q[0] + ' ' + q[q.length - 1]; });
says('two ends', () => { var q = [], s = ''; for (var i = 0; i < 200; i++) { q.unshift(i); if (i % 3 == 0) s += q.pop(); if (i % 5 == 0) s += q.shift(); } return s + show(q).length; });
