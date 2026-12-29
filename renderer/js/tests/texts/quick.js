// The built-ins that take one step where they may and a machine where they must: each on both sides of that line.
const say = (name, run) => { let v; try { v = run(); } catch (e) { v = `${e.constructor.name}: ${e.message}`; } print(`${name}: ${show(v)}`); };
const show = (v) => typeof v === "string" ? v : Array.isArray(v) ? `[${Array.from(v, show)}]` : v && typeof v === "object" ? `{${Object.entries(v).map((of) => of.map(show).join(":"))}}` : Object.is(v, -0) ? "-0" : String(v);
const log = [], seen = (name, v) => { log.push(name); return v; }, logged = () => log.splice(0).join(" ");
const array = [1, 2, 3], holes = [1, , 3], proxy = new Proxy(array, { get: (of, key, r) => seen(`get ${String(key)}`, Reflect.get(of, key, r)) });

say("isArray", () => [array, {}, proxy, "a", undefined, Array.prototype, Object.create(array)].map(Array.isArray));
say("isArray of a proxy that was revoked", () => { const { proxy, revoke } = Proxy.revocable([], {}); revoke(); return Array.isArray(proxy); });

class A {} class B extends A {}
class Even { static [Symbol.hasInstance](v) { return v % 2 === 0; } }
function old() {} const bound = B.bind(null), bare = () => {};
say("instanceof", () => [new B instanceof A, new A instanceof B, 1 instanceof A, null instanceof A, Object.create(null) instanceof Object, new B instanceof bound, new Proxy(new B, {}) instanceof A, 2 instanceof Even, 3 instanceof Even, A instanceof Function, new old instanceof old]);
say("instanceof an object", () => ({}) instanceof ({}));
say("instanceof undefined", () => ({}) instanceof undefined);
say("instanceof an arrow", () => ({}) instanceof bare);
say("a value instanceof an arrow", () => 1 instanceof bare);
old.prototype = 1; say("instanceof what has no prototype", () => ({}) instanceof old);
say("instanceof of a getter", () => { const f = function () {}.bind(); Object.defineProperty(f, "prototype", { get: () => seen("prototype", A.prototype) }); return new A instanceof f; }); print(logged());
say("instanceof what a proxy is of", () => new Proxy({}, { getPrototypeOf: () => seen("getPrototypeOf", A.prototype) }) instanceof A); print(logged());
Object.defineProperty(B, Symbol.hasInstance, { value: () => seen("own", 1) }); say("instanceof by a method of its own", () => ({}) instanceof B); print(logged());

const f = (() => { "use strict"; return function f(...all) { return [this, ...all]; }; })();
function count() { return arguments.length; }
say("call", () => [f.call(), f.call(1), f.call(1, 2, 3, 4, 5, 6, 7), f.call.call(f, 1, 2), f.bind(8, 9).call(1, 2)]);
say("call of a call", () => Function.prototype.call.call(Function.prototype.call, f, 1, 2));
say("call of nothing", () => f.call.call(1));
say("call of a class", () => A.call({}));
say("call in new", () => new f.call());
say("apply", () => [f.apply(1), f.apply(1, null), f.apply(1, undefined), f.apply(1, array), f.apply(1, holes), f.apply(1, { length: 2, 1: "b" })]);
say("apply of a text", () => f.apply(1, "ab"));
say("apply of arguments", () => (function () { return f.apply(this, arguments); }).call(5, 6, 7));
say("apply of arguments that are parameters", () => (function (a, b) { a = 9; return f.apply(b, arguments); })(6, 7));
say("apply of a length that is none", () => [count.apply(0, { length: -1 }), count.apply(0, { length: "2" }), count.apply(0, { length: 1.9 }), count.apply(0, { length: NaN }), count.apply(0, {})]);
say("apply of many", () => [count.apply(0, Array(63)), count.apply(0, Array(64)), count.apply(0, Array(65)), count.apply(0, Array(1000).fill(1))]);
say("apply of a getter", () => f.apply(1, { get length() { return seen("length", 2); }, get 0() { return seen("0", "a"); }, 1: "b" })); print(logged());
say("apply of a proxy", () => f.apply(1, proxy)); print(logged());
say("apply that throws", () => f.apply(1, { get length() { throw new RangeError("no"); } }));
say("bound, called", () => [Math.max.apply(null, array), Math.max.call(null, 4, 2), [].concat.apply([], [[1], [2]]), Object.prototype.toString.call(1)]);

say("String", () => [String(), String(1), String("a"), String(null), String(undefined), String(-0), String(12345678901234567890n), String(Symbol("s")), String([1, [2]]), String({ toString: () => seen("toString", "x") }), typeof new String("a"), String(true), String(1e21)]); print(logged());
say("String of a value that says none", () => String({ toString: () => ({}), valueOf: () => ({}) }));
say("Number", () => [Number(), Number("12"), Number(" 0x1f "), Number("1n"), Number(3n), Number(null), Number(undefined), Number(true), Number(""), Number([5]), Number({ valueOf: () => seen("valueOf", 7) }), typeof new Number(1), Number("-0")]); print(logged());
say("Number of a symbol", () => Number(Symbol("s")));
class N extends Number {} class O extends Object { constructor() { super(1); } }
say("Object", () => { const o = {}; return [Object(o) === o, Object(array) === array, typeof Object(1), Object(1) instanceof Number, Object() instanceof Object, Object.getPrototypeOf(new Object(null)) === Object.prototype, new Object(array) === array, new O() instanceof O, new N(4) + 1]; });

const tagged = { [Symbol.toStringTag]: "T" }, odd = { [Symbol.toStringTag]: 1 }, tags = { get [Symbol.toStringTag]() { return seen("tag", "G"); } };
say("toString", () => [undefined, null, 1, "a", true, 1n, Symbol(), {}, array, f, new Error, new Date, /a/, tagged, odd, tags, proxy, new Proxy(f, {}), new Map, Object(1), Object("a"), Object(false), Object(1n), (function () { return arguments; })(), Object.create(null), Math, JSON, function* () {}, new Uint8Array].map((v) => Object.prototype.toString.call(v))); print(logged());

const all = (it) => { const out = []; for (let n; !(n = it.next()).done;) out.push(n.value); return [...out, it.next().done, "value" in it.next()]; };
say("iterators", () => [all(array.values()), all(holes.entries()), all(array.keys()), all([].values()), all(Array.prototype.values.call({ length: 2, 0: "a" })), all(Array.prototype.entries.call("ab")), all(new Uint8Array(2).entries())]);
say("an iterator whose array grows", () => { const a = [1], it = a.values(), out = [it.next()]; a.push(2); out.push(it.next(), it.next()); a.push(3); out.push(it.next()); return out; });
say("an iterator of a getter", () => all(Array.prototype.values.call({ get length() { return seen("length", 2); }, get 0() { return seen("0", "a"); } }))); print(logged());
say("an iterator's next of another", () => array.values().next.call({}));
say("an iterator of nothing", () => array.values.call(undefined));

say("slice", () => [array.slice(), array.slice(1), array.slice(-2, -1), array.slice(2, 1), array.slice(1.9, "3"), array.slice(NaN, Infinity), array.slice(undefined, undefined), array.slice(-9, 9), array.slice(null)]);
say("slice of holes", () => { const a = holes.slice(); return [a.length, 1 in a, a]; });
say("slice of others", () => [[].slice.call("abc", 1), [].slice.call({ length: 2, 0: 1, 1: 2 }), [].slice.call({ length: 2 }).length, proxy.slice(2)]); print(logged());
say("slice of a class of its own", () => { class C extends Array {} const c = C.from(array).slice(1); return [c instanceof C, c]; });
say("slice of a constructor of its own", () => { const a = [1, 2]; a.constructor = { [Symbol.species]: function (n) { seen(`made ${n}`); return {}; } }; return a.slice(1); }); print(logged());
say("slice with an argument that does something", () => { const a = [1, 2, 3]; return a.slice({ valueOf() { a.length = 1; return 0; } }); });
say("concat", () => [array.concat(), array.concat(4, [5, [6]], "ab"), [].concat(holes, [1]).length, 1 in [].concat(holes), [].concat({ length: 1, 0: 2, [Symbol.isConcatSpreadable]: true }), [].concat(Object.assign([1], { [Symbol.isConcatSpreadable]: false })).length, [].concat.call(1, 2).length, [].concat(undefined, null, [undefined])]);
say("concat of a proxy", () => [0].concat(proxy)); print(logged());
say("concat of many", () => [Array(63).fill(1).concat([1, 2]).length, Array(200).fill(1).concat(Array(200).fill(2)).length]);
say("concat of a class of its own", () => { class C extends Array {} return new C().concat([1]) instanceof C; });
Array.prototype[1] = "above"; say("with an element above", () => [holes.slice(), [].concat(holes), f.apply(0, holes), all(holes.values())]); delete Array.prototype[1];

say("Map and Set", () => { class M extends Map {} return [new Map().size, new Map(null).size, new Map([[1, 2]]).size, new Set("aab").size, new Set(undefined).size, new M() instanceof M, Object.prototype.toString.call(new Set)]; });
say("Map without new", () => Map()); say("Set of no iterable", () => new Set(1));
say("a Map with a set of its own", () => { const { set } = Map.prototype; Map.prototype.set = function (...of) { seen("set"); return set.apply(this, of); }; try { return [new Map([[1, 2]]).size, new Map().size]; } finally { Map.prototype.set = set; } }); print(logged());

say("startsWith", () => ["abc".startsWith("ab"), "abc".startsWith("b", 1), "abc".startsWith(""), "abc".startsWith("", 9), "abc".startsWith("abcd"), "abc".startsWith("a", -5), "undefined".startsWith(), "12".startsWith(1), "abc".startsWith("c", "2")]);
say("endsWith", () => ["abc".endsWith("bc"), "abc".endsWith("b", 2), "abc".endsWith("", 0), "abc".endsWith("abcd"), "abc".endsWith("c", undefined), "abc".endsWith("c", NaN)]);
say("includes", () => ["abc".includes("b"), "abc".includes("a", 1), "abc".includes("", 3), "a".repeat(200).includes("ab"), ("a".repeat(100) + "b").includes("ab", 98)]);
say("startsWith a pattern", () => "a".startsWith(/a/)); say("startsWith what is no pattern", () => { const r = /a/; r[Symbol.match] = false; return "/a/".startsWith(r); });
say("startsWith of a number", () => String.prototype.startsWith.call(123, "12")); say("startsWith of nothing", () => String.prototype.startsWith.call(null, "a"));

say("replace", () => ["aba".replace("a", "x"), "aba".replace(/a/g, "x"), "aba".replace(/a/, "$&$&"), "aba".replace(/b/y, "x"), "abc".replace(/(b)(?<n>c)/, "$2$1$<n>"), "aXbX".replace(/x/gi, (m, at) => m + at), "aaa".replace(/(?:)/g, "-"), "😀".replace(/(?:)/gu, "-"), "a".replace({ [Symbol.replace]: (text, by) => text + by }, "b"), "ab".replace(/z/, "x")]);
say("split", () => ["a-b-c".split("-"), "a-b-c".split("-", 2), "a1b2".split(/\d/), "abc".split(""), "abc".split(), "a,b".split(/(,)/), "ab".split({ [Symbol.split]: (text, limit) => [text, limit] }, 3)]);
say("match and search", () => ["abab".match(/b/g), "abab".match("b").index, "ab".match(/z/), "abab".search(/b/), "ab".search("z"), "a".match({ [Symbol.match]: (text) => text + "!" })]);
say("replace of nothing", () => String.prototype.replace.call(undefined, /a/, "b")); say("replace by what is no function", () => "a".replace({ [Symbol.replace]: 1 }, "b"));
say("flags", () => [/a/dgimsuy.flags, /a/v.flags, /a/.flags, Object.getOwnPropertyDescriptor(RegExp.prototype, "flags").get.call({ global: 1, sticky: "x", hasIndices: 0 }), RegExp.prototype.flags]);
say("flags of a getter of its own", () => { const r = /a/g; Object.defineProperty(r, "global", { value: false }); return [r.flags, "aa".replace(r, "b")]; });
say("test and exec", () => { const g = /b/g, out = []; for (let i = 0; i < 4; i++) out.push(g.test("abab"), g.lastIndex); const y = /b/y; y.lastIndex = 1; out.push(y.exec("ab").index, y.lastIndex, y.exec("ab"), y.lastIndex, /(a)|(b)/.exec("b"), RegExp.$2, RegExp.lastMatch); return out; });
say("test of what is no text", () => [/undefined/.test(), /1/.test(1), /x/.test({ toString: () => "x" }), /null/.test(null)]);
say("test beyond the end", () => { const g = /a/g; g.lastIndex = 9; return [g.test("a"), g.lastIndex, (g.lastIndex = -1, g.test("a")), g.lastIndex, (g.lastIndex = "0", g.test("a")), g.lastIndex]; });
say("test of a frozen one", () => Object.freeze(/a/g).test("a")); say("test of a frozen one that finds nothing", () => Object.freeze(/a/g).test("b")); say("test of a frozen one without a place", () => Object.freeze(/a/).test("a"));
say("test by an exec of its own", () => { const r = /a/; r.exec = () => seen("exec", null); return [r.test("a"), "a".replace(r, "b")]; }); print(logged());
say("test of a long text", () => [/a+b/.test("a".repeat(3000)), /b/.test("a".repeat(5000) + "b")]);
say("a method of another class", () => [/a/.test.call({ exec: () => ({}) }, "b"), Reflect.apply(RegExp.prototype.exec, /a/, ["a"]).length]); say("exec of none", () => RegExp.prototype.exec.call({}, "a"));

// Names found again and again by objects of many shapes, and what changes behind them.
const shapes = [{ a: 1 }, { b: 1, a: 2 }, { c: 1 }, [4], () => {}, Object.create({ a: 5 }), Object.create(null), new A, /a/, new Map], names = ["a", "b", "length", "toString", "size", "none"];
const table = () => shapes.map((of) => names.map((name) => { const v = of[name]; return typeof v === "function" ? "f" : v; }).join()).join(" ");
say("names", table); say("names again", table);
Object.prototype.none = 7; say("one more above", table); delete Object.prototype.none; say("one less above", table);
A.prototype.a = 8; say("one above one", table); Object.defineProperty(A.prototype, "a", { get() { return this === shapes[7]; } }); say("a getter above one", table);
Object.setPrototypeOf(shapes[2], { a: "new", none: 1 }); say("another above", table); Object.setPrototypeOf(shapes[3], null); say("an array of nothing", table); shapes[0].none = 0; delete shapes[1].a; say("one more and one less", table);
