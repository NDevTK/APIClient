/* THE RESUME-SHAPES DOCUMENT: the values ordinary pages hold while an async function waits, one of each kind the
   language and the platform give them: every typed array over one buffer with a DataView, a Map and a Set with an
   iterator part-way, a WeakMap, a RegExp, a Date, a class instance with private state and accessors, a generator and
   an async generator suspended at a yield, a Proxy, a bound function, a frozen object, an Error, a pending promise
   with a reaction, iterator helpers, a matchAll walk and a disposable stack part-way, and platform objects. A second
   fork stands after all of them are made, so each arm's steps must leave the other's alone. Four turns of the event loop run through two arms of a fork, and each turn
   asks every value again, so a park at any boundary leaves members holding all of them. A value that comes back as
   something else throws, which ends the run.
   One of test_forced.c's exploring documents (its TF_DOCS table), made for engine/replaygate.mjs's resume modes. It
   ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_RESUMESHAPES_H
#define ENGINE_HOST_FIXTURE_RESUMESHAPES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_RESUMESHAPES[] =
    "<!doctype html><html><body>"
    "<script>"
    "class RsBase { get kind() { return 'rs'; } }"
    "class RsPoint extends RsBase {"
    "  #x; static made = 0;"
    "  constructor(x) { super(); this.#x = x; RsPoint.made++; }"
    "  move(d) { this.#x += d; return this; }"
    "  get x() { return this.#x; }"
    "}"
    "function rsSay(what, got, want) {"
    "  if (String(got) !== String(want)) throw new Error('resumeshapes: ' + what + ' is ' + got + ', not ' + want);"
    "}"
    "function rsTurn() { return new Promise(function (done) { setTimeout(done, 1); }); }"
    "function* rsGen(n) { try { while (true) n += yield n; } finally { n = -1; } }"
    "async function* rsAsyncGen(n) { while (true) { await null; yield n++; } }"
    "async function rsRun(arm) {"
    "  var buf = new ArrayBuffer(32), view = new DataView(buf), key = {}, sym = Symbol('rs');"
    "  view.setFloat64(8, 1.5); view.setInt16(2, -7, true); view.setBigInt64(16, 5n);"
    "  var arrays = [Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array,"
    "                Float32Array, Float64Array, BigInt64Array, BigUint64Array].map(function (A) {"
    "    return new A(buf, 16, 1); });"
    "  var map = new Map([[key, 'k'], ['two', 2], [3, 'three']]), set = new Set(['a', 'b', 'c']);"
    "  var walk = map.entries(), weak = new WeakMap([[key, 'held']]), re = /r(s)/g, day = new Date(86400000);"
    "  walk.next(); re.exec('xrsrs');"
    "  var point = new RsPoint(3), gen = rsGen(1), later = rsAsyncGen(10);"
    "  gen.next(); await later.next();"
    "  var log = [], proxy = new Proxy({ a: 1 }, { get: function (t, p) { log.push(p); return t[p]; } });"
    "  var bound = RsPoint.prototype.move.bind(point, 2), frozen = Object.freeze({ [sym]: 'sym', list: [1, , 3] });"
    "  var oops = new TypeError('kept', { cause: key }), settle, seen = 0;"
    "  var pending = new Promise(function (ok) { settle = ok; }); pending.then(function (v) { seen = v; });"
    "  var params = new URLSearchParams('a=1&b=2'), heads = new Headers({ 'x-rs': 'h' }), form = new FormData();"
    "  var stop = new AbortController(), text = new TextDecoder(), blob = new Blob(['rs']);"
    "  form.append('f', 'v');"
    "  var nums = function () { return [1, 2, 3, 4, 5, 6].values(); }, disposed = 0;"
    "  var steps = [nums().map(function (x) { return x * 2; }), nums().filter(function (x) { return x > 1; }),"
    "    nums().drop(1), nums().take(5), nums().flatMap(function (x) { return [x, x]; }), nums()];"
    "  if (Iterator.concat) steps.push(Iterator.concat([1, 2], [3, 4, 5, 6]));"
    "  if (Iterator.zip) steps.push(Iterator.zip([nums(), nums()]));"
    "  var finds = 'a1a2a3a4a5a6'.matchAll(/a(.)/g), stack = new DisposableStack();"
    "  var wants = ['4,3,3,2,1,2', '6,4,4,3,2,3', '8,5,5,4,2,4', '10,6,6,5,3,5'];"
    "  steps.forEach(function (s) { s.next(); }); finds.next(); stack.defer(function () { disposed++; });"
    "  if (location.search === '?rs-second') arm += '-second';"
    "  for (var turn = 1; turn <= 4; turn++) {"
    "    await rsTurn();"
    "    rsSay('a DataView', view.getFloat64(8) + ',' + view.getInt16(2, true) + ',' + view.getBigInt64(16), '1.5,-7,5');"
    "    rsSay('the typed arrays', arrays.map(function (a) { return a.length + (a.buffer === buf ? 's' : 'x'); }), "
    "          arrays.map(function () { return '1s'; }));"
    "    rsSay('a Map', map.size + map.get(key) + map.get(3), '3kthree');"
    "    rsSay('a Set', Array.from(set), 'a,b,c');"
    "    rsSay('a WeakMap', weak.get(key), 'held');"
    "    rsSay('a RegExp', re.lastIndex + re.source + re.flags, '3r(s)g');"
    "    rsSay('a Date', day.toISOString(), '1970-01-02T00:00:00.000Z');"
    "    rsSay('a class instance', bound().x + point.kind + RsPoint.made, (3 + 2 * turn) + 'rs1');"
    "    rsSay('a generator', gen.next(1).value, 1 + turn);"
    "    rsSay('an async generator', (await later.next()).value, 10 + turn);"
    "    rsSay('a Proxy', proxy.a + ',' + log.length, '1,' + turn);"
    "    rsSay('a frozen object', Object.isFrozen(frozen) + frozen[sym] + frozen.list.length + (1 in frozen.list), 'truesym3false');"
    "    var got = steps.map(function (s) { return s.next().value; });"
    "    rsSay('the iterator helpers', got.slice(0, 6), wants[turn - 1]);"
    "    if (got.length > 6) rsSay('the joined iterators', got.slice(6).join(), got.length > 7 ? "
    "          (turn + 1) + ',' + (turn + 1) + ',' + (turn + 1) : turn + 1);"
    "    rsSay('a matchAll walk', finds.next().value[1], turn + 1);"
    "    rsSay('an Error', oops.message + (oops.cause === key) + (oops instanceof TypeError), 'kepttruetrue');"
    "    rsSay('platform objects', params.get('b') + heads.get('x-rs') + form.get('f') + stop.signal.aborted + blob.size +"
    "          text.encoding, '2hvfalse2utf-8');"
    "  }"
    "  rsSay('a Map iterator', walk.next().value, 'two,2');"
    "  stack.defer(function () { disposed++; }); stack.dispose();"
    "  rsSay('a disposable stack', disposed + ',' + stack.disposed, '2,true');"
    "  settle(9); await null; await null;"
    "  rsSay('a pending promise', seen, 9);"
    "  fetch('/api/resumeshapes/' + arm);"
    "}"
    "rsRun(location.hash === '#other' ? 'other' : 'plain');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
