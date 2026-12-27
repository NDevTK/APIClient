// The page of members.rs.
let number = 0, sources = 0, made_calls = 0;
// The calls whose names have this alone, while somebody looks at one.
const ONLY = "";
const known = (name, example) => unknown(Object.keys({ [name + sources++]: 0 })[0], example);
// What is given: a text, one of a number, one of JSON, a number, whether something is, and an object that is one of them.
const kinds = {
    text: () => known('h', 'ab'),
    digits: () => known('h', '1'),
    long: () => 'x'.repeat(200) + known('h', 'ab'),
    number: () => known('h', 'ab').length,
    json: () => JSON.parse(known('h', '["ab"]'))[0],
    member: () => JSON.parse(known('h', '{"a":"ab"}')),
    boolean: () => known('h', 'ab') === 'q',
    object: () => { const v = known('h', 'ab'); return { toString: () => v, valueOf: () => v }; },
    list: () => [known('h', 'ab'), known('h', 'cd')],
    absent: () => JSON.parse(known('h', '{"b":1}')).a,
    either: () => JSON.parse(known('h', '[null]'))[0],
    stored: () => { localStorage.clear(); return localStorage.getItem(Object.keys({ ['s' + sources++]: 0 })[0]); },
    derived: () => known('h', 'ab,1').split(',')[1],
    chosen: () => ['ab', null, 1, {}][known('h', 'ab').length],
    given: () => { let v; known('h', 'ab').replace(/a(z)?/, (_, a) => { v = a; }); return v; },
    options: () => new Proxy({}, { get: (_, key) => typeof key === 'symbol' ? undefined : known('h', 'ab'), has: () => true, ownKeys: () => [] }),
};
const element = name => document.createElement(name);
const svg = name => document.createElementNS('http://www.w3.org/2000/svg', name);
// How one of each interface is made whose constructor does not make it without arguments.
const made = {
    Window: () => window, Location: () => location, History: () => history, Navigator: () => navigator, Document: () => new Document,
    HTMLDocument: () => document, Storage: () => localStorage, Text: () => new Text('a b'), Comment: () => new Comment('a b'),
    DOMTokenList: () => document.body.classList, NamedNodeMap: () => element('p').attributes, Attr: () => document.createAttribute('a'),
    CSSStyleDeclaration: () => element('p').style, CSSStyleSheet: () => new CSSStyleSheet, DOMStringMap: () => element('p').dataset,
    URL: () => new URL('https://a.test/?a=1'), Request: () => new Request('/'), WebSocket: () => null, Worker: () => null,
    Range: () => new Range, Selection: () => getSelection(), TreeWalker: () => document.createTreeWalker(document),
    NodeIterator: () => document.createNodeIterator(document), DOMImplementation: () => document.implementation,
    HTMLCollection: () => document.children, NodeList: () => document.querySelectorAll('p'), ShadowRoot: () => element('p').attachShadow({ mode: 'open' }),
    CustomElementRegistry: () => customElements, Crypto: () => crypto, SubtleCrypto: () => crypto.subtle, Performance: () => performance,
    CanvasRenderingContext2D: () => element('canvas').getContext('2d'), File: () => new File(['a'], 'a'), Blob: () => new Blob(['a b']),
    MediaQueryList: () => matchMedia('all'), Screen: () => screen, CacheStorage: () => caches, CookieStore: () => cookieStore,
    IDBFactory: () => indexedDB, RegExp: () => /a(b)?/g, Function: () => function f(a) { return a; }, Promise: () => Promise.resolve(1),
    Uint8Array: () => new Uint8Array(4), DataView: () => new DataView(new ArrayBuffer(8)), ArrayBuffer: () => new ArrayBuffer(8),
    String: () => 'ab cd', Number: () => 12.5, Boolean: () => true, Symbol: () => Symbol('a'), BigInt: () => 5n, Date: () => new Date(0),
    Event: () => new Event('a'), CustomEvent: () => new CustomEvent('a'), MessageEvent: () => new MessageEvent('a'),
};
for (const name of ['a', 'area', 'audio', 'base', 'button', 'canvas', 'details', 'dialog', 'embed', 'fieldset', 'form', 'iframe', 'img', 'input', 'label',
    'li', 'link', 'map', 'meta', 'meter', 'object', 'ol', 'option', 'optgroup', 'output', 'p', 'param', 'picture', 'pre', 'progress', 'q', 'script',
    'select', 'slot', 'source', 'span', 'style', 'table', 'tbody', 'td', 'tr', 'template', 'textarea', 'title', 'track', 'video', 'html', 'body', 'head']) {
    made[element(name).constructor.name] ??= () => element(name);
}
for (const name of ['svg', 'a', 'circle', 'path', 'text', 'use', 'g', 'rect', 'image']) made[svg(name).constructor.name] ??= () => svg(name);
// What ends the page, stops for the person, or gives what every page has another one of.
const left = new Set(['unknown', 'close', 'print', 'alert', 'confirm', 'prompt', 'constructor', 'debugger']);

// A call that leaves the page at a gap is told to be left out where it began, and the page goes on behind it.
const attempt = (name, call) => {
    if (number++ < FIRST || ONLY && !name.includes(ONLY)) return;
    print('at ' + (number - 1) + ' ' + name);
    if (unknown('goes', 'on') == 'not') return;
    made_calls++;
    try { const v = call(); if (v && typeof v.catch === 'function') v.catch(() => {}); } catch (e) {}
    try { document.body.replaceChildren(); document.head.replaceChildren(); } catch (e) {}
};
// What was set is read as everything that may show it.
const reads = (of, owner) => {
    for (const key of Reflect.ownKeys(owner)) {
        const own = Reflect.getOwnPropertyDescriptor(owner, key);
        if (own.get && !left.has(key) && !/^(offset|client|scroll|inner|outer)[A-Z]/.test(key)) try { String(own.get.call(of)); } catch (e) {}
    }
    if (of instanceof Element) String([of.outerHTML, getComputedStyle(of).color, of.cloneNode(true), of.matches('[id=a]')]);
};
const tries = (name, of, object, owner) => {
    for (const key of Reflect.ownKeys(owner)) {
        if (left.has(key)) continue;
        const own = Reflect.getOwnPropertyDescriptor(owner, key), of_key = name + '.' + String(key);
        for (const [kind, give] of Object.entries(kinds)) {
            if (own.set) attempt(of_key + ' = ' + kind, () => {
                const to = object();
                if (to instanceof Node && !to.isConnected && to.nodeType === 1) document.body.append(to);
                own.set.call(to, give());
                if (['text', 'long', 'number'].includes(kind)) reads(to, owner);
            });
            if (typeof own.value !== 'function') continue;
            for (const count of [1, 2, 3]) {
                if (count > 1 && own.value.length < count) continue;
                attempt(of_key + ' of ' + count + ' ' + kind, () => own.value.apply(object(), Array.from({ length: count }, give)));
            }
            if (own.value.length > 1) attempt(of_key + ' of a known one and ' + kind, () => own.value.call(object(), 'a', give(), give()));
        }
    }
};
for (const name of Object.getOwnPropertyNames(window).sort()) {
    let of;
    try { of = window[name]; } catch (e) { continue; }
    if (typeof of !== 'function' && !(['JSON', 'Math', 'Reflect', 'Intl', 'CSS'].includes(name))) continue;
    if (typeof of === 'function' && of.prototype) {
        for (const [kind, give] of Object.entries(kinds)) {
            attempt('new ' + name + ' of ' + kind, () => new of(give()));
            attempt('new ' + name + ' of two ' + kind, () => new of(give(), give()));
        }
        tries(name + '.prototype', of, made[name] ?? (() => new of()), of.prototype);
    }
    tries(name, of, () => of, of);
}
tries('window', window, () => window, window);
// What the language itself does with one.
const o = { ab: 1, a: { ab: 2 }, f() { return this; } }, does = {
    'a key of a literal': x => ({ [x]: 1, b: 2, [x]: 3 }), 'the name of a function': x => ({ [x]: function () {}, [x + 1]: () => 1 }),
    'the name of a method': x => ({ [x]() {} }), 'the name of an accessor': x => ({ get [x]() { return 1; }, set [x](v) {} }),
    'the name of a class': x => ({ [x]: class {} }), 'the key of a field': x => new class { [x] = 1; static [x] = () => 2; },
    'the key of a class\'s method': x => class { [x]() {} static [x]() {} get [x + 1]() {} }, 'what a class extends': x => class extends x {},
    'a read under it': x => [o[x], o?.a?.[x], [1, 2][x], 'ab'[x], (() => 1)[x], new Uint8Array(2)[x], arguments0(x)[x]],
    'a write under it': x => { const p = {}, a = [1]; p[x] = 1; a[x] = 2; new Uint8Array(2)[x] = 1; p[x]++; a[x] += 1; p[x] ??= 1; (() => 1)[x] = 1; return [p, a]; },
    'a call under it': x => o[x](), 'a call of it': x => x(1), 'new of it': x => new x(1), 'a tag': x => x`a${1}`,
    'a member of it': x => [x.a, x.length, x[0], x['ab'], x.constructor, x.toString, x?.a?.b], 'a method of it': x => x.toLowerCase().match(/a/),
    'a write to it': x => { x.a = 1; x[0] = 1; x.length = 2; }, 'a deletion from it': x => delete x.a, 'a deletion under it': x => delete ({ ab: 1 })[x],
    'in it': x => 'a' in x, 'it in': x => x in o, 'instanceof it': x => o instanceof x, 'it instanceof': x => x instanceof Object,
    'a spread': x => [...x], 'a spread in a call': x => Math.max(...x), 'its properties': x => ({ ...x }), 'its parts': x => { const { a, length, ...r } = x; return r; },
    'its elements': x => { const [a, , b = 1, ...r] = x; return r; }, 'for of': x => { for (const a of x) print(typeof a); }, 'for in': x => { for (const a in x) print(typeof a); },
    'its type': x => typeof x, arithmetic: x => [-x, +x, ~x, !x, x + 1, 1 + x, x - 1, x * x, x ** 2, x % 2, x >>> 1, x | 0, x & 1n], comparison: x => [x < 1, x > 'a', x == 1, x === 'ab', x != null, x >= x],
    'a template': x => `a${x}b${[x]}`, 'a switch': x => { switch (x) { case 1: case 'ab': return 1; default: return 2; } }, 'a throw': x => { throw x; },
    'an increment': x => { x++; --x; return x; }, 'a condition': x => [x ? 1 : 2, x && 1, x || 1, x ?? 1], 'yield*': x => [...(function* () { yield* x; })()],
    'a with': x => Function('x', 'with (x) { return typeof a; }')(x), 'an eval': x => eval(x), 'an await': async x => (await x) + 1, 'a function of it': x => Function(x, 'return 1'),
    'whether it is a text': x => typeof x === 'string', 'whether it is a number': x => typeof x === 'number', 'whether it is null': x => x === null,
    'whether it is a list': x => Array.isArray(x), 'an own member of it': x => Object.hasOwn(x, 'a'),
    'a test of it': x => /^a(b)?/.test(x), 'a match of it': x => /^a(b)?/g.exec(x), 'a replacement in it': x => String(x).replace(/(a)|(b)/g, (m, a, b) => a + b),
    'JSON of it': x => JSON.stringify([x, { x }]), 'a JSON text': x => JSON.parse(x), 'one of a list': x => [['ab', 'c'].includes(x), ['ab'].indexOf(x), new Set(['ab']).has(x)],
    'its parts by methods': x => [x.slice(1), x.split(','), x.indexOf('b'), x.trim(), x.at(0), x.padEnd(4), x.replace('a', 'b')],
    'its elements by methods': x => [x.map(y => y), x.filter(Boolean), x.join(), x.concat([1]), x.forEach(y => y), x.some(y => y == 1)],
    'its number': x => [parseInt(x), Number(x), Math.max(x, 1), x.toFixed(1)], 'its keys': x => [Object.keys(x), Object.entries(x), Object.assign({}, x)],
    'its escape': x => [encodeURIComponent(x), escape(x), btoa(x)], 'its decoding': x => decodeURIComponent(x), 'an address of it': x => new URL(x, 'https://a.test/').href,
    'an attribute of it': x => { const e = element('p'); e.setAttribute('title', x); e.className = x; return e.outerHTML; }, 'an element found by it': x => document.querySelector(x),
    'parameters of it': x => [...new URLSearchParams(x)], 'the characters of it': x => Array.from(x, y => y),
    'an error of it': x => { const e = new Error(x, { cause: x }); e.name = x; return e.stack + e; }, 'a class of it': x => { const f = () => 1; Object.defineProperty(f, 'name', { value: x }); return f.name + f; },
};
const arguments0 = function (x) { return arguments; };
for (const [name, call] of Object.entries(does)) for (const [kind, give] of Object.entries(kinds)) attempt(name + ', ' + kind, () => { const v = call(give()); print(typeof v); return JSON.stringify(v) + String(v); });
// One after the other: what the path was asked for the first stands when the second comes.
for (const [first, one] of Object.entries(does)) for (const [second, two] of Object.entries(does)) {
    for (const [kind, give] of Object.entries(kinds)) attempt(first + ' and then ' + second + ', ' + kind, () => {
        const v = give();
        try { one(v); } catch (e) {}
        two(v);
    });
}
// A value of JSON behind two answers about it: what stands for it has both.
const guards = {
    'a text': x => typeof x === 'string', 'a number': x => typeof x === 'number', 'a truth': x => typeof x === 'boolean', 'an object': x => typeof x === 'object',
    'a list': x => Array.isArray(x), truthy: x => !!x, nullish: x => x == null, null: x => x === null,
};
for (const [first, one] of Object.entries(guards)) for (const [second, two] of Object.entries(guards)) {
    for (const [name, call] of Object.entries(does)) for (const kind of ['json', 'absent', 'either']) attempt(first + ', ' + second + ', ' + name + ', ' + kind, () => {
        const v = kinds[kind]();
        if (one(v)) print('is ' + first);
        if (two(v)) print('is ' + second);
        call(v);
    });
}
print('made ' + made_calls);
