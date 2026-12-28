const tries = (what) => { try { const v = what(); return typeof v === 'symbol' ? String(v) : v; } catch (e) { return `${e.name}: ${e.message}`; } };
const memory = new WebAssembly.Memory({ initial: 1, maximum: 3, shared: true }), Shared = memory.buffer.constructor;
const names = (of) => Object.getOwnPropertyNames(of).map((name) => { const d = Object.getOwnPropertyDescriptor(of, name); return `${name}${'value' in d ? typeof d.value === 'function' ? d.value.length : '' : ' get'}${+!!d.writable}${+d.enumerable}${+d.configurable}`; }).join();
// The two interfaces, and what a buffer that agents share says of itself.
print(names(Atomics), String(Atomics), typeof Atomics); print(names(Shared), names(Shared.prototype), Shared.length, Shared.name); print(Shared[Symbol.species] === Shared, String(new Shared(1)));
let b = new Shared(8), g = new Shared(4, { maxByteLength: 16 });
print(b.byteLength, b.growable, b.maxByteLength, g.byteLength, g.growable, g.maxByteLength, Object.keys(b).length);
print(tries(() => Shared(1)), '|', tries(() => new Shared(-1)), '|', tries(() => new Shared(1, { maxByteLength: 0 })), '|', tries(() => new Shared(2 ** 53)), '|', tries(() => new Shared(2 ** 40)));
const over = new Uint8Array(g), fixed = new Uint8Array(g, 1, 2); g.grow(9); print(over.length, fixed.length, g.byteLength, tries(() => g.grow(8)), '|', tries(() => g.grow(17)), '|', tries(() => b.grow(8)), '|', tries(() => g.grow()));
print(tries(() => ArrayBuffer.prototype.slice.call(b, 0)), '|', tries(() => Shared.prototype.slice.call(new ArrayBuffer(1))), '|', tries(() => Object.getOwnPropertyDescriptor(ArrayBuffer.prototype, 'byteLength').get.call(b)), '|', tries(() => Object.getOwnPropertyDescriptor(Shared.prototype, 'growable').get.call({})));
new Uint8Array(b).set([1, 2, 3, 4, 5, 6, 7, 8]); print(new Uint8Array(b.slice(2, -1)).join(), b.slice(1).constructor === Shared, b.slice(9).byteLength, new DataView(b, 2).getUint16(0), ArrayBuffer.isView(b), new Uint16Array(b).toString());
// Each operation of each kind of element, over either kind of buffer.
for (const Of of [Int8Array, Uint8Array, Int16Array, Uint16Array, Int32Array, Uint32Array, BigInt64Array, BigUint64Array]) {
  const big = Of.name.startsWith('Big'), n = big ? BigInt : Number, out = [];
  for (const buffer of [new ArrayBuffer(16), new Shared(16)]) {
    const a = new Of(buffer), say = (v) => out.push(typeof v === 'bigint' ? `${v}n` : v);
    say(Atomics.store(a, 1, n(-3))); say(Atomics.load(a, 1)); say(Atomics.add(a, 1, n(5))); say(Atomics.sub(a, 1, n(3))); say(a[1]); say(Atomics.or(a, 1, n(6))); say(Atomics.and(a, 1, n(12))); say(Atomics.xor(a, 1, n(9))); say(a[1]);
    say(Atomics.exchange(a, 1, n(300))); say(Atomics.compareExchange(a, 1, n(300), n(7))); say(Atomics.compareExchange(a, 1, a[1], n(8))); say(a[1]);
  }
  print(Of.name, out.join(' '));
}
const i = new Int32Array(new Shared(16)), plain = new Int32Array(4), l = new BigInt64Array(new Shared(16));
print(Object.is(Atomics.store(i, 0, -0), 0), Atomics.store(i, 0, 3.7), Atomics.store(i, 0, NaN), Atomics.store(i, 0, 2 ** 40 + 1), i[0], Atomics.store(i, '1', '5'), i[1], Atomics.store(i, 0, Infinity), i[0], Atomics.store(i));
for (const wrong of [() => Atomics.add([], 0, 1), () => Atomics.add(new Float64Array(1), 0, 1), () => Atomics.add(new Uint8ClampedArray(1), 0, 1), () => Atomics.load(new DataView(b), 0), () => Atomics.load(i, 4), () => Atomics.load(i, -1), () => Atomics.load(i, 'x'), () => Atomics.load(i, Infinity), () => Atomics.add(l, 0, 1), () => Atomics.add(i, 0, 1n), () => Atomics.store(l, 0), () => Atomics.load(null),
  () => { const a = new Int8Array(4); return Atomics.add(a, 0, { valueOf() { a.buffer.transfer(); return 1; } }); }, () => { const r = new ArrayBuffer(8, { maxByteLength: 8 }), a = new Int8Array(r); return Atomics.add(a, 6, { valueOf() { r.resize(4); return 1; } }); }, () => { const a = new Int8Array(4); a.buffer.transfer(); return Atomics.load(a, 0); },
  () => Atomics.notify(new Int8Array(b), 0), () => Atomics.notify([]), () => Atomics.notify(plain, 0), () => Atomics.notify(i, 0, -5), () => Atomics.notify(i, 9), () => Atomics.notify(l, 0), () => Atomics.notify(new Uint32Array(b), 0),
  () => Atomics.wait(plain, 0, 0, 0), () => Atomics.wait(new Int16Array(b), 0, 0, 0), () => Atomics.wait(i, 9, 0, 0), () => Atomics.wait(i, 0, Symbol(), 0), () => Atomics.wait([], 0, 0), () => Atomics.waitAsync(plain, 0, 0), () => Atomics.waitAsync(new Float32Array(1), 0, 0), () => Atomics.waitAsync(i, 7, 0), () => Atomics.waitAsync(l, 0, 0)])
  print(tries(wrong));
for (const n of [1, 2, 3, 4, 8, 16, '4', undefined, -1]) print(n, Atomics.isLockFree(n));
print(tries(() => Atomics.pause()), tries(() => Atomics.pause(4)), tries(() => Atomics.pause(-0)), tries(() => Atomics.pause(1.5)), '|', tries(() => Atomics.pause('1')), '|', tries(() => Atomics.pause(null)));
i[0] = 1; for (const w of [Atomics.waitAsync(i, 0, 0), Atomics.waitAsync(i, 0, 1, 0), Atomics.waitAsync(i, 0, 1, -5), Atomics.waitAsync(l, 0, 1n)]) print(Object.keys(w).join(), w.async, w.value);
// A memory of a module that agents share.
let was = memory.buffer; print(was.byteLength, was.growable, Object.isFrozen(was), memory.grow(1), memory.buffer === was, was.byteLength, memory.buffer.byteLength, tries(() => was.grow(3)), '|', tries(() => new WebAssembly.Memory({ initial: 1, shared: true })), '|', tries(() => memory.grow(5)));
new Uint8Array(was)[5] = 9; print(new Uint8Array(memory.buffer)[5]);
const waits = [Atomics.waitAsync(i, 0, 1), Atomics.waitAsync(i, 0, 1), Atomics.waitAsync(i, 1, 5), Atomics.waitAsync(i, 0, 1)]; print(waits.map((w) => w.async).join(), Atomics.notify(i, 0, 2), Atomics.notify(i, 0), Atomics.notify(i, 0));
waits.forEach((w, k) => w.value.then((v) => print(k, v))); Promise.resolve().then(() => print('a job'));
