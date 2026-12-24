//! Scripts and what they print, run three ways that must not differ: in one go; with a rest after every instruction, a
//! trace at every rest and the frame written away and read back; and as two worlds of one fork taken at each rest in
//! turn. Every expected line is what Chrome 159.0.8154.112 prints.

use renderer_base::Work;
use renderer_compile::compiler;
use renderer_heap::World;
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::unknown::Path;
use renderer_js::{finish, heap};

fn begin(store: &Store, source: &str) -> (World, u32) {
    let code = compiler::compile(store, source).expect("a script that is read");
    let mut world = World::new(&heap(1 << 32));
    let mut interpreter = Interpreter::new(store);
    let path = interpreter.path(&mut world.mem);
    world.set_anchor(path);
    interpreter.enter(&mut world.mem, &mut world.stack, path, code);
    (world, code)
}

/// One instruction; whether the script has ended.
fn step(interpreter: &mut Interpreter<'_>, world: &mut World) -> bool {
    let mut work = Work::new(1);
    let path = world.anchor();
    match interpreter.run(&mut world.mem, &mut world.stack, path, &mut work) {
        Rest::Quantum | Rest::Full => false,
        Rest::Missing(code) => {
            renderer_js::make(interpreter.store, code, 1).expect("a function that is built");
            false
        }
        Rest::Done(_) => !interpreter.enter_job(&mut world.mem, &mut world.stack, path),
        rest => panic!("the script ended in {rest:?}"),
    }
}

/// What it printed, a line for each new line in it.
fn lines(interpreter: &Interpreter<'_>) -> Vec<String> {
    let all = interpreter.printed.join("\n");
    all.split('\n').map(str::to_owned).collect()
}

fn check(source: &str, expected: &[&str]) {
    let store = Store::new();
    let (mut world, _) = begin(&store, source);
    let mut interpreter = Interpreter::new(&store);
    assert!(matches!(
        finish(&mut interpreter, &mut world, 1000),
        Rest::Done(_)
    ));
    assert_eq!(lines(&interpreter), expected, "in one go");

    let (mut world, _) = begin(&store, source);
    let mut interpreter = Interpreter::new(&store);
    let mut spare = None;
    while !step(&mut interpreter, &mut world) {
        world.collect_all();
        // The world runs on as its own fork, and the side that was left is dropped at the next rest.
        let other = world.fork();
        spare = Some(world.switch(other));
    }
    drop(spare);
    assert_eq!(
        lines(&interpreter),
        expected,
        "with a trace and a switch at every instruction"
    );

    let (mut world, _) = begin(&store, source);
    let (mut one, mut two) = (Interpreter::new(&store), Interpreter::new(&store));
    let mut other = Some(world.fork());
    let mut turn = 0u32;
    while !step(
        if turn.is_multiple_of(2) {
            &mut one
        } else {
            &mut two
        },
        &mut world,
    ) {
        turn += 1;
        if turn.is_multiple_of(7) {
            world.collect();
        }
        other = Some(world.switch(other.take().expect("the world not run")));
    }
    world.switch(other.expect("the world not run"));
    assert!(step(
        if turn.is_multiple_of(2) {
            &mut two
        } else {
            &mut one
        },
        &mut world
    ));
    assert_eq!(lines(&one), expected, "the first of two worlds in turn");
    assert_eq!(lines(&two), expected, "the second of two worlds in turn");
}

#[test]
fn errors_are_thrown_and_caught_at_any_depth() {
    check(
        "(function () {
            try { null.x } catch (e) { print(e) }
            try { undefinedName } catch (e) { print(e, typeof undefinedName) }
            try { (function g(n) { if (n == 0) throw { m: 'deep' }; g(n - 1) })(600) } catch (e) { print(e.m) }
            try { q; let q = 1 } catch (e) { print(e) }
            const k = 1; try { k = 2 } catch (e) { print(e) }
            try { k() } catch (e) { print(e) }
            var e; try { k() } catch (x) { e = x } e.message = { toString: () => 'its own' }; print(e);
            var first = e, last = e;
            for (let i = 0; i < 3; i++) { try { k() } catch (x) { last.message = x; last = x } }
            print(first);
        })();",
        &[
            "TypeError: Cannot read properties of null (reading 'x')",
            "ReferenceError: undefinedName is not defined undefined",
            "deep",
            "ReferenceError: Cannot access 'q' before initialization",
            "TypeError: Assignment to constant variable.",
            "TypeError: k is not a function",
            "TypeError: its own",
            "TypeError: TypeError: TypeError: TypeError: k is not a function",
        ],
    );
}

#[test]
fn numbers_and_operators() {
    check(
        "var x = 1; x = x++ + ++x; print(x); var u; print(u === undefined, u == null, 0 || 'z', 0 ?? 'y', null ?? 'q', 1 && 2);
        do { x-- } while (x > 0); print(x);
        print(0.1 + 0.2, 1e21, 1 / 3, 1e-7, 123456789012, -0, 5 % 3, 7 / 2 | 0, -1 >>> 0, 1 << 31);
        print(2147483647 + 1, -2147483648 - 1, 65536 * 65536, 1 / 0, 0 / 0, 1 < 2 ? 'less' : 'more', !0, ~5, -(3));",
        &[
            "4",
            "true true z 0 q 2",
            "0",
            "0.30000000000000004 1e+21 0.3333333333333333 1e-7 123456789012 0 2 3 4294967295 -2147483648",
            "2147483648 -2147483649 4294967296 Infinity NaN less true -6 -3",
        ],
    );
}

#[test]
fn objects_grow_past_their_row_and_functions_have_their_properties() {
    check(
        "function A(a) { this.a = 1; this.b = 2; this.c = 3; this.d = 4 }
        var o = new A(); o.e = 5; o.f = 6; o.g = 7; o.h = 8; o.e = 50;
        print(o.a + o.b + o.c + o.d + o.e + o.f + o.g + o.h, o.z);
        print(A.length, A.name, A.prototype.constructor === A, typeof A, typeof o);
        A.prototype.m = function () { return this.h }; print(o.m()); A.extra = 9; print(A.extra, A.length);
        var a = [1, 2, 3, , 5]; a[5] = 6; for (let i = 0; i < a.length; i++) print(a[i]);",
        &["81 undefined", "1 A true function object", "8", "9 1", "1", "2", "3", "undefined", "5", "6"],
    );
}

#[test]
fn each_turn_of_a_loop_has_its_own_bindings() {
    check(
        "var fs = []; for (let i = 0; i < 5; i++) { if (i == 1) continue; if (i == 4) break; let j = i * 10; fs[fs.length] = () => i + j }
        print(fs.length, fs[0](), fs[1](), fs[2]());
        function counter() { let n = 0; return { up() { return ++n }, down: () => --n } }
        var c = counter(), d = counter(); c.up(); c.up(); d.down(); print(c.up(), d.up());
        { function inner() { return 'inner' } print(inner()) }",
        &["3 0 22 33", "3 0", "inner"],
    );
}

/// Runs every world the script's questions lead to, the likely answer first, in turns of `quantum` with a trace after
/// each, and returns what each printed.
fn explore(source: &str, quantum: u32) -> Vec<Vec<String>> {
    let store = Store::new();
    let (mut world, _) = begin(&store, source);
    let mut interpreter = Interpreter::new(&store);
    let mut others = Vec::new();
    let mut ended = Vec::new();
    loop {
        let path = world.anchor::<Path>();
        let mut work = Work::new(quantum);
        match interpreter.run(&mut world.mem, &mut world.stack, path, &mut work) {
            Rest::Quantum | Rest::Full => world.collect_all(),
            Rest::Missing(code) => renderer_js::make(&store, code, 100).expect("built"),
            Rest::Fork { likely, .. } => {
                let mut other = world.fork();
                let first = likely.unwrap_or(true);
                world.mem.edit(path).answer(first);
                other = world.switch(other);
                world.mem.edit(path).answer(!first);
                other = world.switch(other);
                others.push((other, interpreter.printed.clone()));
            }
            Rest::Done(_) => {
                ended.push(std::mem::take(&mut interpreter.printed));
                let Some((root, printed)) = others.pop() else {
                    return ended;
                };
                interpreter.printed = printed;
                world.switch(root);
            }
            rest => panic!("the script ended in {rest:?}"),
        }
    }
}

fn worlds(source: &str, expected: &[&[&str]]) {
    for quantum in [1, 3, 1000] {
        assert_eq!(explore(source, quantum), expected, "in turns of {quantum}");
    }
}

#[test]
fn a_question_nothing_settles_runs_a_world_for_each_answer() {
    worlds(
        "var u = unknown('q', 5), o = { n: 0 };
        if (u) { o.n = 1; print('yes') } else { o.n = 2; print('no') }
        if (u) print('again yes', o.n); else print('again no', o.n);",
        &[&["yes", "again yes 1"], &["no", "again no 2"]],
    );
    worlds(
        "var u = unknown('q', 3); var s = 0;
        if (u === 7) { s = u + 1; print(s) } else print(u + 1);",
        &[&["unknown() 4"], &["8"]],
    );
    worlds(
        "var u = unknown('q'); print(u, typeof u, u.length, !u); print(u > 2 ? 'more' : 'less');
        print(u === undefined || u == null ? 'none' : 'some');",
        &[
            &["unknown(q) unknown() unknown() unknown()", "more", "none"],
            &["unknown(q) unknown() unknown() unknown()", "more", "none"],
            &["unknown(q) unknown() unknown() unknown()", "more", "some"],
            &["unknown(q) unknown() unknown() unknown()", "less", "none"],
            &["unknown(q) unknown() unknown() unknown()", "less", "none"],
            &["unknown(q) unknown() unknown() unknown()", "less", "some"],
        ],
    );
}

#[test]
fn texts_are_joined_cut_and_compared() {
    check(
        "var s = ''; for (var i = 0; i < 100; i++) s += i + ',';
        print(s.length, s.slice(0, 12), s.slice(-7), s[5], s[1000], s.slice(3, 9)[1], s.charCodeAt(50), s.charCodeAt(-1));
        var t = ''; for (var i = 99; i >= 0; i--) t = i + ',' + t;
        print(s === t, s == t, s !== t + '', s < t + 'a', s + 'b' > t + 'a', s <= t, s === t.slice(1) + 'x');
        var o = {}; o['a' + 'b'] = 1; o[7] = 2; print(o.ab, o['7'], o[7], o['a' + 'b'], o.zz);
        print('' + 1.5 + true + null + undefined, 'a' < 'b', 'a' < 'B', 'ab' < 'abc', typeof (s + t), !('' + ''), !('a' + ''));
        var u = '\\u20ac' + '\\ud800'; print(u.length, u.charCodeAt(0), u.charCodeAt(1), (s + u).charCodeAt(290));",
        &[
            "290 0,1,2,3,4,5, ,98,99, , undefined 2 50 NaN",
            "true true false true true true false",
            "1 2 2 1 undefined",
            "1.5truenullundefined true false true string true false",
            "2 8364 55296 8364",
        ],
    );
}

#[test]
fn a_text_says_which_units_came_from_an_unknown() {
    let store = Store::new();
    let (mut world, _) = begin(
        &store,
        "var h = unknown('location.hash', '#name=world&x=1'), known = 'a long text that nobody else gave, ';
        var s = known + known + h.slice(1) + '!' + h, out = s.slice(68, 90), whole = s, plain = known + known; s.charCodeAt(80);
        out.charCodeAt(3); whole.charCodeAt(75);",
    );
    let mut interpreter = Interpreter::new(&store);
    let end = finish(&mut interpreter, &mut world, 1);
    assert!(matches!(end, Rest::Done(_)), "{end:?}");
    let path = world.anchor::<Path>();
    let mut read = |name: &str| {
        let v = interpreter.global(&mut world.mem, path, store.name(name));
        renderer_js::unknown::example(&world.mem, v).expect("an example")
    };
    let (out, whole, plain) = (read("out"), read("whole"), read("plain"));
    let mem = &world.mem;
    assert_eq!(
        text::whole(&store, mem, out).to_string(),
        ", name=world&x=1!#name"
    );
    let runs = |v, start, len| {
        let runs = text::runs(&store, mem, v, start, len).into_iter();
        runs.map(|r| (r.at, r.len, r.from, r.from_len, r.made))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        runs(out, 0, 22),
        [(2, 14, 1, 14, false), (17, 5, 0, 5, false)]
    );
    assert_eq!(runs(whole, 72, 3), [(0, 3, 3, 3, false)]);
    assert_eq!(runs(whole, 0, 60), []);
    assert_eq!(runs(plain, 0, 70), []);
}

/// An unknown's empty text, or a cut that takes nothing, still says where units of another text would be.
#[test]
fn a_run_without_units_says_where_some_would_be() {
    let store = Store::new();
    let (mut world, _) = begin(
        &store,
        "var none = unknown('a', ''), some = unknown('b', 'xy'), before = '#' + none, behind = none + '#';
        var both = '<' + none + '>' + some, end = some.slice(2), inside = '#' + some.slice(1, 1) + '!';
        print(none, before, behind, both, end, inside);",
    );
    let mut interpreter = Interpreter::new(&store);
    let end = finish(&mut interpreter, &mut world, 1);
    assert!(matches!(end, Rest::Done(_)), "{end:?}");
    let path = world.anchor::<Path>();
    let runs = ["none", "before", "behind", "both", "end", "inside"].map(|name| {
        let v = interpreter.global(&mut world.mem, path, store.name(name));
        let v = renderer_js::unknown::example(&world.mem, v).expect("an example");
        let len = text::len(&store, &world.mem, v);
        let runs = text::runs(&store, &world.mem, v, 0, len).into_iter();
        runs.map(|r| (r.at, r.len, r.from)).collect::<Vec<_>>()
    });
    let expected: [&[_]; 6] = [
        &[(0, 0, 0)],
        &[(1, 0, 0)],
        &[(0, 0, 0)],
        &[(1, 0, 0), (2, 2, 0)],
        &[(0, 0, 2)],
        &[(1, 0, 1)],
    ];
    assert_eq!(runs, expected);
}

#[test]
fn a_path_holds_to_its_answers() {
    // Four worlds and not sixteen: below 5, from 5 to 9, from 9 on, and NaN, of which no order holds.
    worlds(
        "var u = unknown('n', 3), l = 0;
        if (u < 5) l += 1; if (u < 9) l += 2; if (5 > u) l += 4; if (u >= 5) l += 8; print(l);",
        &[&["7"], &["10"], &["0"], &["8"]],
    );
    worlds(
        "var u = unknown('s', 'a'), l = 0;
        if (u === 'b') l += 1; if (u !== 'b') l += 2; if ('b' === u) l += 4; if (u == null) l += 8; if (u != null) l += 16;
        print(l, u);",
        &[&["18 unknown(s) a"], &["10 unknown(s) a"], &["21 b"]],
    );
}

#[test]
fn a_loop_that_forks_each_turn_holds_only_what_lives() {
    let source = "var log = [], n = 0; while (unknown('go', 1)) { n++; log = [n]; }";
    let store = Store::new();
    let (mut world, _) = begin(&store, source);
    let mut interpreter = Interpreter::new(&store);
    let path = world.anchor::<Path>();
    let mut held = Vec::new();
    for turn in 0..100_000 {
        loop {
            let mut work = Work::new(100);
            match interpreter.run(&mut world.mem, &mut world.stack, path, &mut work) {
                Rest::Quantum => {}
                Rest::Missing(code) => renderer_js::make(&store, code, 100).expect("built"),
                Rest::Full => world.collect(),
                Rest::Fork { likely, .. } => {
                    assert_eq!(likely, Some(true));
                    break;
                }
                rest => panic!("the loop ended in {rest:?}"),
            }
        }
        // The arm that leaves the loop runs to its end and is dropped.
        let mut other = world.fork();
        world.mem.edit(path).answer(false);
        assert!(matches!(
            finish(&mut interpreter, &mut world, 100),
            Rest::Done(_)
        ));
        other = world.switch(other);
        drop(other);
        world.mem.edit(path).answer(true);
        if turn % 10_000 == 9_999 {
            held.push(world.held());
        }
    }
    // What is young when it is read is garbage of the last turns, at most a trace's worth.
    assert!(held.iter().all(|held| *held < 4 << 20), "{held:?}");
}

#[test]
fn a_jump_leaves_what_it_names() {
    check(
        r#"
            function pick(v) {
              let out = 0;
              switch (v) {
                case 1: out = out * 10 + 1;
                case 2: out = out * 10 + 2; break;
                default: out = out * 10 + 9;
                case 3: { let k = 3; out = out * 10 + k; }
              }
              return out;
            }
            print(pick(1)); print(pick(2)); print(pick(3)); print(pick(4));
            let seen = [];
            outer: for (let i = 0; i < 4; i++) {
              for (let j = 0; j < 4; j++) {
                if (j === 2) continue outer;
                if (i === 2) break outer;
                seen[seen.length] = function () { return i * 10 + j; };
              }
            }
            print(seen.length); print(seen[0]()); print(seen[3]());
            block: { print("in"); if (seen) break block; print("never"); }
            for (let i = 0; i < 3; i++) {
              switch (i) { case 1: let f = function () { return i * 100; }; print(f()); continue; }
              print(i);
            }
            switch (5) { case 6: print("no"); }
            print(typeof late); { print(late()); function late() { return "late"; } } print(late());
            let commas = (1, 2, 3); print(commas);
            print((function twice(a, a) { return a; })(1, 2));
            "#,
        &[
            "12",
            "2",
            "3",
            "93",
            "4",
            "0",
            "11",
            "in",
            "0",
            "100",
            "2",
            "undefined",
            "late",
            "late",
            "3",
            "2",
        ],
    );
}

#[test]
fn a_finally_runs_on_every_way_out() {
    check(
        r#"
            function way(k) {
              let log = 0;
              let inner = function (d) { log = log * 10 + d; };
              let end = function () {
                outer: for (let i = 0; i < 3; i++) {
                  let keep = function () { return i; };
                  try {
                    try {
                      inner(1);
                      if (k === 0) return "r" ;
                      if (k === 1) throw "t";
                      if (k === 2) break outer;
                      if (k === 3) continue;
                      if (k === 4) { try { return "kept"; } finally { inner(5); } }
                      if (k === 5) null.x;
                    } catch (e) { inner(2); if (k === 5) throw "again"; if (k === 1) return keep(); }
                    finally { inner(3); if (k === 6) return "over"; }
                  } finally { inner(4); if (i === 1) break; }
                }
                return "end";
              };
              try { print(end()); } catch (e) { print(e); }
              print(log);
            }
            for (let k = 0; k < 8; k++) way(k);
            let f = function () { try { throw 1; } finally { return 2; } }; print(f());
            let g = function () { let x = 1; try { return x; } finally { x = 2; } }; print(g());
            let h = function () { lab: try { return 1; } finally { break lab; } return 3; }; print(h());
            "#,
        &[
            "r", "134", "0", "1234", "end", "134", "end", "134134", "kept", "1534", "again",
            "1234", "over", "134", "end", "134134", "2", "1", "3",
        ],
    );
}

#[test]
fn a_logical_assignment_writes_only_what_is_missing() {
    check(
        r#"
            let o = { a: 0, b: 1, c: null };
            let runs = 0;
            let one = function (v) { runs = runs + 1; return v; };
            print(o.a ||= one(5)); print(o.b ||= one(6)); print(o.b &&= one(8)); print(o.c ??= one(9)); print(o.a ??= one(10));
            print(o.a); print(o.b); print(o.c); print(runs);
            let v; v ??= 3; v &&= v + 1; print(v);
            const k = 1; k ||= 2; print(k); try { k &&= 2; } catch (e) { print("constant"); }
            let p = ["x"]; let i = 0; p[(i = i + 1) - 1] &&= "y"; print(p[0]); print(i);
            "#,
        &[
            "5", "1", "8", "9", "5", "5", "8", "9", "3", "4", "1", "constant", "y", "1",
        ],
    );
}

#[test]
fn a_parameter_has_its_default_when_it_is_undefined() {
    check(
        r#"
            function f(a, b = a + 1, c = function () { return a + b; }) { a = 10; return c() * 100 + b; }
            print(f(1)); print(f(1, 5)); print(f(1, undefined)); print(f(1, 2, function () { return 9; })); print(f.length);
            let g = (a = 1, b) => { return b; }; print(g(1, 2)); print(g.length);
            print(((x = 3) => x)()); print(((x = 3) => x)(null));
            function early(a = b, b = 1) { return a; } try { early(); } catch (e) { print("early"); } print(early(4));
            function own(x, y = function () { return x; }) { var x; let was = x; x = 2; return was * 100 + y() * 10 + x; } print(own(7));
            function hold(a = 1) { { function inner() { return a; } } return inner(); } print(hold()); print(hold(6));
            "#,
        &[
            "1202", "1505", "1202", "902", "1", "2", "0", "3", "null", "early", "4", "772", "1",
            "6",
        ],
    );
}

#[test]
fn an_optional_chain_ends_where_nothing_is() {
    check(
        r#"
            let o = { a: { b: 7, f: function (x) { return x + this.b; } }, none: null };
            let calls = 0;
            let count = function () { calls = calls + 1; return "b"; };
            print(o?.a?.b); print(o.none?.a.b.c); print(o.none?.[count()]); print(calls);
            print(o.a?.[count()]); print(calls);
            print(o.a?.f(1)); print(o.a.f?.(2)); print((o.a?.f)(3)); print(o.none?.f(count())); print(o.a.g?.(count())); print(calls);
            print(o.a?.f(o.none?.b ?? 4)); print(typeof o.none?.x);
            if (o.none?.b) print("no"); else print("else");
            try { (o.none?.f)(1); } catch (e) { print("threw"); }
            let x = { x: 5 }; x = x?.x; print(x);
            "#,
        &[
            "7",
            "undefined",
            "undefined",
            "0",
            "7",
            "1",
            "8",
            "9",
            "10",
            "undefined",
            "undefined",
            "1",
            "11",
            "undefined",
            "else",
            "threw",
            "5",
        ],
    );
}

#[test]
fn a_loop_over_an_iterable_closes_it() {
    check(
        r#"
            (function () {
              let log = []; function make(n) { return { i: 0, [Symbol.iterator]() { return this }, next() { return { done: this.i >= n, value: this.i++ } }, return(v) { log.push('closed'); return {} } } }
              for (let x of make(5)) { if (x == 1) continue; if (x == 3) break; log.push(x) }
              (function () { for (let x of make(5)) return })(); try { for (let x of make(5)) throw 'out' } catch (e) { log.push(e) } print(log.join());
              a: for (let x of make(3)) { for (let y of make(3)) { if (y == 1) continue a; if (x == 2) break a } } print(log.length);
              let fs = []; for (let x of [1, 2, 3]) fs.push(() => x); print(fs.map(f => f()).join()); for (const [k, v] of Object.entries({ a: 1, b: 2 })) print(k, v);
              let keys = []; for (let k in { b: 1, a: 2, 1: 3, 0: 4, __proto__: { c: 5, a: 6 } }) keys.push(k); print(keys.join()); for (var i in 'ab') keys.push(i); print(keys.length, i);
              let o = { a: 1, b: 2, c: 3 }; for (let k in o) { print(k); delete o.b } for (let k in null) print('never'); let arr = [1, 2]; for (let v of arr) { if (arr.length < 5) arr.push(v * 2) } print(arr.join());
              try { for (let x of 5); } catch (e) { print(e) } try { for (let x of { [Symbol.iterator]() { return 1 } }); } catch (e) { print(e) }
            })();
            "#,
        &[
            "0,2,closed,closed,closed,out",
            "10",
            "1,2,3",
            "a 1",
            "b 2",
            "0,1,b,a,c",
            "7 1",
            "a",
            "c",
            "1,2,2,4,4",
            "TypeError: 5 is not iterable",
            "TypeError: Result of the Symbol.iterator method is not an object",
        ],
    );
}

#[test]
fn a_pattern_takes_apart_what_it_is_given() {
    check(
        r#"
            (function () {
              let [a, , b = 5, ...c] = [1, 2, undefined, 4, 5]; print(a, b, c.join());
              let { x, y: { z = 'dz', ...rest }, ['k' + 1]: k = 'dk', ...others } = { x: 1, y: { q: 2, w: 3 }, m: 4, n: 5 };
              print(x, z, JSON_(rest), k, JSON_(others));
              function JSON_(o) { return Object.keys(o).map(k => k + ':' + o[k]).join('|') }
              function f({ a = 1, b } = {}, [c, d] = [3, 4], ...e) { return [a, b, c, d, e.length].join() }
              print(f(), f({ b: 2 }, 'xy', 1, 2), f.length);
              let o = {}; [o.a, o['b']] = [1, 2]; ({ p: o.c, ...o.d } = { p: 3, r: 4 }); print(o.a, o.b, o.c, o.d.r);
              let s = 1, t = 2; [s, t] = [t, s]; print(s, t);
              try { let { u } = null } catch (e) { print(e.name) }
              try { let [u] = {} } catch (e) { print(e.name) }
              let log = []; let it = { [Symbol.iterator]() { return { next() { log.push('next'); return { done: false, value: 1 } }, return() { log.push('return'); return {} } } } };
              let [one] = it; print(log.join()); log.length = 0; let [q1, ...[]] = [1]; for (let v of it) { break } print(log.join());
              let names = { fn: function () {}, arrow: () => 1 }; let { fn: { name: n1 }, g = () => 1 } = names; print(n1, g.name);
            })();
            "#,
        &[
            "1 5 4,5",
            "1 dz q:2|w:3 dk m:4|n:5",
            "1,,3,4,0 1,2,x,y,2 0",
            "1 2 3 4",
            "2 1",
            "TypeError",
            "TypeError",
            "next,return",
            "next,return",
            "fn g",
        ],
    );
}

#[test]
fn arguments_are_the_parameters_in_sloppy_code() {
    check(
        r#"
            (function (a, b, c) { arguments[0] = 9; print(a); b = 7; print(arguments[1], arguments.length, Object.keys(arguments).join(), [].slice.call(arguments).join()); delete arguments[0]; arguments[0] = 3; print(a, arguments[0]); c = 5; print(arguments[2]); Object.freeze(arguments); b = 1; print(arguments[1]); var f = () => { b = 44; return arguments[1] }; print(f()); })(1, 2);
            (function (a, a) { a = 3; print(arguments[0], arguments[1]) })(1, 2);
            function ext(o) { o = o || {}; return inner.apply(null, arguments) } function inner(x) { return typeof x } print(ext(null), ext(0));
            "#,
        &[
            "9",
            "7 2 0,1 9,7",
            "9 3",
            "undefined",
            "7",
            "7",
            "1 3",
            "object object",
        ],
    );
}

#[test]
fn built_ins_of_texts_and_arrays() {
    check(
        r#"
            (function () {
              print('abcabc'.indexOf('c', 3), 'abc'.at(-1), 'a-b-c'.split('-').join('+'), 'abc'.split('').length, 'aXbX'.replace('X', '$&$&'), 'aXbX'.replaceAll('X', m => m + '!'), ' x '.trim() + '|', 'ab'.padStart(5, 'xy'), 'ab'.repeat(3), 'abc'.substring(2, 0), 'abc'.substr(-2, 1), 'ÄßI'.toLowerCase(), 'äß'.toUpperCase());
              let a = [5, 1, 10]; print(a.sort().join(), a.sort((x, y) => x - y).join(), [3, 1, 2].toSorted().join(), a.concat([1], 2).length, a.slice(-2).join(), a.splice(1, 1, 'q', 'r').join(), a.join());
              print([1, [2, [3, [4]]]].flat(Infinity).join(), [1, 2].flatMap(x => [x, x]).join(), Array.from({ length: 3 }, (_, i) => i * i).join(), [1, 2, 3].findLast(x => x < 3), [NaN].includes(NaN), [1, 2, 3].reduceRight((a, b) => a + '-' + b), Array(3).fill(0).join());
              print((255).toString(16), (0.1).toFixed(20), (1234.5678).toFixed(2), (1e21).toString(), (123.456).toPrecision(4), (0.000001234).toExponential(2), parseInt('0x1f'), parseFloat('3.14abc'), Number(' 12 '), Number('1_0'), Number.MAX_SAFE_INTEGER, (25).toString(36));
              print(Object.entries({ a: 1 }).join(), Object.assign({}, { a: 1 }, null, { b: 2 }).b, Object.fromEntries([['x', 1]]).x, Object.getOwnPropertyNames('ab').join(), Object.isFrozen(Object.freeze([1])), Object.is(-0, 0));
              let ws = new WeakMap, k = {}; ws.set(k, 1); print(ws.get(k), ws.has({}), [...Map.groupBy([1, 2, 3], x => x % 2).keys()].join());
              print(encodeURIComponent('a b&ü€'), decodeURIComponent('%E2%82%AC'), encodeURI('http://x/ä?a=b#c'), escape_('x')); function escape_(x) { return typeof x } try { decodeURIComponent('%') } catch (e) { print(e) }
              print([1, 2, 3, 4].copyWithin(0, 2).join(), [3, 2, 1].reverse().join(), [,1].indexOf(undefined), 'x'.localeCompare('y'), 'abc'.codePointAt(1), String.fromCodePoint(128512).length, isNaN('x'), Math.hypot(3, 4), Math.sign(-3), Math.trunc(-4.7), Math.round(-0.5), Math.clz32(1), Math.fround(5.5), Math.imul(3, 4));
            })();
            "#,
        &[
            "5 c a+b+c 3 aXXbX aX!bX! x| xyxab ababab ab b äßi ÄSS",
            "1,10,5 1,5,10 1,2,3 5 5,10 5 1,q,r,10",
            "1,2,3,4 1,1,2,2 0,1,4 2 true 3-2-1 0,0,0",
            "ff 0.10000000000000000555 1234.57 1e+21 123.5 1.23e-6 31 3.14 12 NaN 9007199254740991 p",
            "a,1 2 1 0,1,length true false",
            "1 false 1,0",
            "a%20b%26%C3%BC%E2%82%AC € http://x/%C3%A4?a=b#c string",
            "URIError: URI malformed",
            "3,4,3,4 1,2,3 -1 -1 98 2 true 5 -1 -4 0 31 5.5 12",
        ],
    );
}

#[test]
fn classes_have_fields_accessors_and_a_heritage() {
    check(
        r#"
            (function () {
              let log = [];
              class A { #p = 1; static s = 's'; f = log.push('f'); ['c' + 1] = 2; constructor(x) { this.x = x; log.push('A') } get p() { return this.#p } set p(v) { this.#p = v }
                static #count = 0; static make(x) { A.#count++; return new this(x) } static get count() { return A.#count } #m() { return 'm' + this.#p } m() { return this.#m() } has(o) { return #p in o } static { this.block = 'b' + this.s } }
              class B extends A { y = this.x + 1; constructor() { let before = () => this.x; super(7); this.z = before() } m() { return 'B' + super.m() } get p() { return super.p * 10 } set p(v) { super.p = v } static make() { return super.make(3) } }
              let b = new B; print(b.x, b.y, b.z, b.p, b.m(), b.c1, log.join()); b.p = 4; print(b.p, b.m(), A.count, B.make().x, A.count, A.block);
              print(b instanceof A, b.has(b), b.has({}), typeof A, A.name, B.length, Object.getOwnPropertyNames(A.prototype).join(), Object.keys(b).join());
              try { A() } catch (e) { print(e) } try { class C extends A { constructor() { this.x } } new C } catch (e) { print(e) }
              class E extends Array { sum() { return this.reduce((a, b) => a + b, 0) } } let e = E.of(1, 2, 3); print(e.sum(), e.length, e.map(x => x * 2) instanceof E, Array.isArray(e));
              let F = class Named { static n = Named.name; who() { return new.target === undefined } }; print(F.n, new F().who());
              class G { constructor() { this.t = new.target.name } } class H extends G {} print(new H().t, new G().t);
              let o = { __proto__: { hi() { return 'hi ' + this.n } }, n: 'o', hi() { return super.hi() + '!' }, get g() { return this.n }, set g(v) { this.n = v }, async a() {}, *gen() {} };
              print(o.hi(), o.g, (o.g = 'z', o.n), o.a.name, o.gen.name, Object.getOwnPropertyDescriptor(o, 'g').get.name);
              class X extends TypeError { constructor(m) { super(m); this.name = 'X' } } try { throw new X('mine') } catch (e) { print(e, e instanceof TypeError, e instanceof X) }
            })();
            "#,
        &[
            "7 8 7 10 Bm1 2 f,A",
            "40 Bm4 0 7 1 bs",
            "true true false function A 0 constructor,p,m,has f,c1,x,y,z",
            "TypeError: Class constructor A cannot be invoked without 'new'",
            "ReferenceError: Must call super constructor in derived class before accessing 'this' or returning from derived constructor",
            "6 3 true true",
            "Named true",
            "H G",
            "hi o! o z a gen get g",
            "X: mine true true",
        ],
    );
}

#[test]
fn dates_are_read_and_written_as_chrome_does() {
    check(
        r#"
            var d = new Date(2024, 1, 29, 13, 5, 9, 7); print(d.getTime(), d, d.toISOString(), JSON.stringify(d), d.toUTCString(), d.toLocaleString(), d.toLocaleDateString(), d.toLocaleTimeString(), +d, d + 1, d - 1);
            print(new Date(NaN), new Date(0).toDateString(), new Date(0).toTimeString(), Date.UTC(99, 0), Date.UTC(2020), new Date(8.64e15 + 1).getTime(), new Date(-62198755200000).toISOString(), new Date(-62198755200000).toString(), new Date(-1).getMilliseconds());
            var t = ['2024-01-02', '2024-01-02T03:04', '2024-01-02T03:04:05.6789Z', '2024-01-02T24:00:00Z', '2024-01-02T25:00', 'Jan 5', '5', 'Jan 5, 2020 3:04 PM', '5 January 2020 03:04:05 GMT+0200', 'Tue, 02 Jan 2024 03:04:05 GMT', '1/2/2024', '1/2/99', '2024/1/2', '12:30', 'foo', 'foo 2024', '2024 foo', '2024-1-2', '2024-13-01', '2024-01-02 03:04:05', '2024-01-02T03:04:05+05:30', '+012024-01-01', '-000001-01-01', '-000000-01-01', 'Thu Jan 01 1970 00:00:00 GMT+0000 (Coordinated Universal Time)', '1 Jan 2020 EST', '2020-01-01 (x (y)) 3:04', '32', '0', 'Mon 25 Dec 1995 13:30 +0430', '12:30:15.5 1/1/2020', '2020-01-01T00:00:00.1', '20200101', '1/1/2020 13:00 PM', 'Dec 25, 1995 12 am', '', '2024-02-30', '2024-01-32', 'Sept 5 2020'];
            for (var s of t) { var x = Date.parse(s); print(s, x) }
            d = new Date(2020, 0, 31); print(d.setMonth(1), d.setFullYear(2021), d.setHours(25, 61), d.setDate(0), d.setYear(99), d.setUTCSeconds(NaN), d.setHours(1), d.setFullYear(2000), d.getDay(), d.getYear(), d.getTimezoneOffset());
            print(typeof Date(), typeof Date.now(), new Date(new Date(5)).getTime(), new Date('5').getTime(), new Date([2020]).getTime(), new Date(undefined).getTime(), new Date(null).getTime(), Date.length, Object.prototype.toString.call(d), d[Symbol.toPrimitive]('number'), d.toGMTString === d.toUTCString);
            try { new Date(NaN).toISOString() } catch (e) { print(e) } try { Date.prototype.getTime.call({}) } catch (e) { print(e) } try { d[Symbol.toPrimitive]('x') } catch (e) { print(e) } print(new Date(NaN).toJSON());
            "#,
        &[
            "1709211909007 Thu Feb 29 2024 13:05:09 GMT+0000 (Coordinated Universal Time) 2024-02-29T13:05:09.007Z \"2024-02-29T13:05:09.007Z\" Thu, 29 Feb 2024 13:05:09 GMT 2/29/2024, 1:05:09 PM 2/29/2024 1:05:09 PM 1709211909007 Thu Feb 29 2024 13:05:09 GMT+0000 (Coordinated Universal Time)1 1709211909006",
            "Invalid Date Thu Jan 01 1970 00:00:00 GMT+0000 (Coordinated Universal Time) 915148800000 1577836800000 NaN -000001-01-01T00:00:00.000Z Fri Jan 01 -0001 00:00:00 GMT+0000 (Coordinated Universal Time) 999",
            "2024-01-02 1704153600000",
            "2024-01-02T03:04 1704164640000",
            "2024-01-02T03:04:05.6789Z 1704164645678",
            "2024-01-02T24:00:00Z 1704240000000",
            "2024-01-02T25:00 NaN",
            "Jan 5 978652800000",
            "5 988675200000",
            "Jan 5, 2020 3:04 PM 1578236640000",
            "5 January 2020 03:04:05 GMT+0200 1578186245000",
            "Tue, 02 Jan 2024 03:04:05 GMT 1704164645000",
            "1/2/2024 1704153600000",
            "1/2/99 915235200000",
            "2024/1/2 1704153600000",
            "12:30 NaN",
            "foo NaN",
            "foo 2024 1704067200000",
            "2024 foo NaN",
            "2024-1-2 1704153600000",
            "2024-13-01 NaN",
            "2024-01-02 03:04:05 1704164645000",
            "2024-01-02T03:04:05+05:30 1704144845000",
            "+012024-01-01 317273587200000",
            "-000001-01-01 -62198755200000",
            "-000000-01-01 978307200000",
            "Thu Jan 01 1970 00:00:00 GMT+0000 (Coordinated Universal Time) 0",
            "1 Jan 2020 EST 1577854800000",
            "2020-01-01 (x (y)) 3:04 1577847840000",
            "32 1956528000000",
            "0 946684800000",
            "Mon 25 Dec 1995 13:30 +0430 819882000000",
            "12:30:15.5 1/1/2020 1577881815500",
            "2020-01-01T00:00:00.1 1577836800100",
            "20200101 NaN",
            "1/1/2020 13:00 PM NaN",
            "Dec 25, 1995 12 am NaN",
            " NaN",
            "2024-02-30 1709251200000",
            "2024-01-32 NaN",
            "Sept 5 2020 1599264000000",
            "1583107200000 1614643200000 1614736860000 1614477660000 920167260000 NaN NaN 946684800000 6 100 0",
            "string number 5 988675200000 1577836800000 NaN 0 7 [object Date] 946684800000 true",
            "RangeError: Invalid time value",
            "TypeError: this is not a Date object.",
            "TypeError: Invalid hint: x",
            "null",
        ],
    );
}

#[test]
fn generators_rest_where_they_yield() {
    check(
        r#"
            (function () {
              function* g(a) { let x = yield a; print('got', x); try { yield* [1, 2]; let r = yield* inner(); print('r', r) } catch (e) { print('caught', e); yield 'c' } finally { print('fin') } return 'end' }
              function* inner() { try { yield 'i' } finally { print('inner fin') } return 'ir' }
              let i = g('a'); let show = r => print(r.value, r.done); show(i.next('lost')); show(i.next('X')); show(i.next()); show(i.next()); show(i.next()); show(i.next());
              i = g(); i.next(); i.next(); i.next(); i.next(); show(i.throw('T')); show(i.return('R')); show(i.next());
              print([...(function* () { for (let n = 0; ; n++) { if (n > 3) return; yield n * n } })()].join(), String(g()), g.constructor.name);
              let o = { *[Symbol.iterator]() { yield* [3, 4] } }; print([...o].join(), Object.getPrototypeOf(g).constructor === g.constructor);
              let r; function* self() { r.next() } r = self(); try { r.next() } catch (e) { print(e) }
            })();
            "#,
        &[
            "a false",
            "got X",
            "1 false",
            "2 false",
            "i false",
            "inner fin",
            "r ir",
            "fin",
            "end true",
            "undefined true",
            "got undefined",
            "inner fin",
            "caught T",
            "c false",
            "fin",
            "R true",
            "undefined true",
            "0,1,4,9 [object Generator] GeneratorFunction",
            "3,4 true",
            "TypeError: Generator is already running",
        ],
    );
}

#[test]
fn in_and_instanceof_ask_the_object() {
    check(
        r#"
            (function () {
              let o = { a: undefined, __proto__: { b: 1 } }; print('a' in o, 'b' in o, 'c' in o, 0 in [1], 1 in [1], 'length' in [], Symbol.iterator in []);
              function F() {} let f = new F; print(f instanceof F, f instanceof Object, {} instanceof F, Object.create(null) instanceof Object, 5 instanceof Number);
              let even = { [Symbol.hasInstance](n) { return n % 2 == 0 } }; print(2 instanceof even, 1 instanceof even, f instanceof F.bind(null));
              try { 1 in 2 } catch (e) { print(e) } try { 1 instanceof 2 } catch (e) { print(e) } try { ({}) instanceof (() => 1) } catch (e) { print(e) }
              print(delete o.a, 'a' in o, delete [].length, (function () { 'use strict'; try { delete [].length } catch (e) { return String(e) } })());
              let p = new Proxy({}, { has(t, k) { return k == 'x' }, get(t, k) { return 'got ' + String(k) }, ownKeys() { return ['q'] }, getOwnPropertyDescriptor() { return { value: 1, enumerable: true, configurable: true } } }); print('x' in p, 'y' in p, p.z, Object.keys(p).join());
            })();
            "#,
        &[
            "true true false true false true true",
            "true true false false false",
            "true false true",
            "TypeError: Cannot use 'in' operator to search for '1' in 2",
            "TypeError: Right-hand side of 'instanceof' is not an object",
            "TypeError: Function has non-object prototype 'undefined' in instanceof check",
            "true false false TypeError: Cannot delete property 'length' of [object Array]",
            "true false got z q",
        ],
    );
}

#[test]
fn jobs_run_in_the_order_they_were_made() {
    check(
        r#"
            (function () {
              let sleep = v => new Promise(r => r(v)); let log = s => print(s);
              async function a(n) { log('a' + n); let v = await sleep(n + 1); log('a then ' + v); try { await Promise.reject(new Error('no')) } catch (e) { log(e.message) } finally { log('fin') } return v }
              a(1).then(v => log('done ' + v)); log('sync'); Promise.resolve(1).then(() => log('p1')).then(() => log('p2')).then(() => { throw 'x' }).catch(e => log('c ' + e)).finally(() => log('f'));
              Promise.all([1, sleep(2), { then(r) { r(3) } }]).then(v => log('all ' + v)); Promise.allSettled([1, Promise.reject(2)]).then(v => log(v.map(x => x.status + (x.value || x.reason)).join()));
              Promise.race([sleep(1), 2]).then(v => log('race ' + v)); Promise.any([Promise.reject(1), sleep(5)]).then(v => log('any ' + v)); Promise.any([Promise.reject(1)]).catch(e => log(e.name + e.errors + e.message));
              (async () => { for await (let x of [sleep(1), 2]) log('fa ' + x); async function* ag() { let q = yield 1; log('q ' + q); yield* [2, sleep(3)]; return 4 } let it = ag(); it.next(); it.next('Q').then(r => log('n ' + r.value)); for await (let v of it) log('ag ' + v) })();
              (async () => { await null; throw new TypeError('late') })().catch(e => log(e)); new Promise((r, j) => { r(1); j(2); throw 3 }).then(v => log('once ' + v));
              let p = Promise.resolve(); print(p.then === Promise.prototype.then, Promise.resolve(p) === p, String(p)); let self; self = new Promise(r => setTimeout_ = r); setTimeout_(self); self.catch(e => log(e));
            })();
            "#,
        &[
            "a1",
            "sync",
            "true true [object Promise]",
            "a then 2",
            "p1",
            "once 1",
            "TypeError: Chaining cycle detected for promise #<Promise>",
            "no",
            "fin",
            "p2",
            "fulfilled1,rejected2",
            "race 1",
            "any 5",
            "AggregateError1All promises were rejected",
            "fa 1",
            "TypeError: late",
            "done 2",
            "all 1,2,3",
            "c x",
            "fa 2",
            "f",
            "q Q",
            "n 2",
            "ag 3",
        ],
    );
}

#[test]
fn json_is_read_and_written() {
    check(
        r#"
            print(JSON.stringify({ a: [1, 'x"\n', null, undefined, () => 1, NaN, true], b: { c: new Date_() }, d: undefined, e: Object(5), f: 'é€\ud800' })); function Date_() { this.toJSON = k => 'j' + k }
            print(JSON.stringify({ a: 1, b: [1, { c: 2 }], z: [], y: {} }, null, 2), JSON.stringify([1], null, '--'), JSON.stringify({ a: 1, b: { a: 2, c: 3 } }, ['a', 'b']), JSON.stringify({ a: 1, b: 2 }, (k, v) => k == 'a' ? undefined : v));
            print(JSON.stringify(undefined), JSON.stringify('a'), JSON.stringify(Object('s')), JSON.stringify(null)); var c = { a: { b: [0] } }; c.a.b.push({ x: c }); try { JSON.stringify(c) } catch (e) { print(e) } c = []; c[0] = c; try { JSON.stringify(c) } catch (e) { print(e) } try { JSON.stringify(1n) } catch (e) { print(e) }
            var o = JSON.parse(' {"a":[1,2.5,-3e2,{"b":null}],"c":"x\\u0041\\n","1":true,"a":0, "__proto__": 5} '); print(Object.keys(o).join(), o.a, o.c, o[1], o.__proto__);
            print(JSON.parse('[1,[2,3],{"a":4}]', function (k, v, c) { return Array.isArray(v) ? v.length : typeof v == 'object' ? Object.keys(v).join() : v * 2 }), JSON.stringify(JSON.parse('{"a":1,"b":[1,2]}', (k, v) => k === 'a' ? undefined : v)));
            for (var t of ['', '{', '[1,]', '{"a"}', '{"a":1,}', '{a:1}', 'abc', 'undefined', '[1 2]', '"a', '"\t"', '01', '-', '1.', '1e', '{"a":1 "b"}', '1 2', '[1,2,3,4,5,6,7,8,9,x,1,2,3,4,5,6,7]', 'nul', '"\\x"', '"\\u00g0"', '<!doctype html><html>', '\n\n  }', "{'a':1}", '[', '[1', '{"a":', 'tru', '"abc" x']) try { JSON.parse(t); print('ok', t) } catch (e) { print(e) }
            "#,
        &[
            "{\"a\":[1,\"x\\\"\\n\",null,null,null,null,true],\"b\":{\"c\":\"jc\"},\"e\":5,\"f\":\"é€\\ud800\"}",
            "{",
            "  \"a\": 1,",
            "  \"b\": [",
            "    1,",
            "    {",
            "      \"c\": 2",
            "    }",
            "  ],",
            "  \"z\": [],",
            "  \"y\": {}",
            "} [",
            "--1",
            "] {\"a\":1,\"b\":{\"a\":2}} {\"b\":2}",
            "undefined \"a\" \"s\" null",
            "TypeError: Converting circular structure to JSON",
            "    --> starting at object with constructor 'Object'",
            "    |     property 'a' -> object with constructor 'Object'",
            "    |     property 'b' -> object with constructor 'Array'",
            "    |     index 1 -> object with constructor 'Object'",
            "    --- property 'x' closes the circle",
            "TypeError: Converting circular structure to JSON",
            "    --> starting at object with constructor 'Array'",
            "    --- index 0 closes the circle",
            "TypeError: Do not know how to serialize a BigInt",
            "1,a,c,__proto__ 0 xA",
            " true 5",
            "3 {\"b\":[1,2]}",
            "SyntaxError: Unexpected end of JSON input",
            "SyntaxError: Expected property name or '}' in JSON at position 1 (line 1 column 2)",
            "SyntaxError: Unexpected token ']', \"[1,]\" is not valid JSON",
            "SyntaxError: Expected ':' after property name in JSON at position 4 (line 1 column 5)",
            "SyntaxError: Expected double-quoted property name in JSON at position 7 (line 1 column 8)",
            "SyntaxError: Expected property name or '}' in JSON at position 1 (line 1 column 2)",
            "SyntaxError: Unexpected token 'a', \"abc\" is not valid JSON",
            "SyntaxError: \"undefined\" is not valid JSON",
            "SyntaxError: Expected ',' or ']' after array element in JSON at position 3 (line 1 column 4)",
            "SyntaxError: Unterminated string in JSON at position 2 (line 1 column 3)",
            "SyntaxError: Bad control character in string literal in JSON at position 1 (line 1 column 2)",
            "SyntaxError: Unexpected number in JSON at position 1 (line 1 column 2)",
            "SyntaxError: No number after minus sign in JSON at position 1 (line 1 column 2)",
            "SyntaxError: Unterminated fractional number in JSON at position 2 (line 1 column 3)",
            "SyntaxError: Exponent part is missing a number in JSON at position 2 (line 1 column 3)",
            "SyntaxError: Expected ',' or '}' after property value in JSON at position 7 (line 1 column 8)",
            "SyntaxError: Unexpected non-whitespace character after JSON at position 2 (line 1 column 3)",
            "SyntaxError: Unexpected token 'x', ...\"5,6,7,8,9,x,1,2,3,4,\"... is not valid JSON",
            "SyntaxError: Unexpected end of JSON input",
            "SyntaxError: Bad escaped character in JSON at position 2 (line 1 column 3)",
            "SyntaxError: Bad Unicode escape in JSON at position 5 (line 1 column 6)",
            "SyntaxError: Unexpected token '<', \"<!doctype \"... is not valid JSON",
            "SyntaxError: Unexpected token '}', \"",
            "",
            "  }\" is not valid JSON",
            "SyntaxError: Expected property name or '}' in JSON at position 1 (line 1 column 2)",
            "SyntaxError: Unexpected end of JSON input",
            "SyntaxError: Expected ',' or ']' after array element in JSON at position 2 (line 1 column 3)",
            "SyntaxError: Unexpected end of JSON input",
            "SyntaxError: Unexpected end of JSON input",
            "SyntaxError: Unexpected non-whitespace character after JSON at position 6 (line 1 column 7)",
        ],
    );
}

#[test]
fn regular_expressions_find_and_replace() {
    check(
        r#"
            print(/a(b)?(?<n>c)/g.exec('xacb').index, 'aBcabc'.replace(/b(c)/gi, '[$1$&$`]'), /x/.test('axb'), String(/a\/b/gim), new RegExp('/').source, RegExp('').source);
            var m = /(?<y>\d{4})-(?<m>\d\d)/.exec('on 2024-05 '); print(m.join('|'), m.index, m.input, m.groups.y, m.groups.m, m.length, Object.keys(m).join());
            print('2024-05'.replace(/(?<y>\d+)-(?<m>\d+)/, '$<m>/$<y>$<zz>$3$$'), 'aaa'.replace(/a/g, (x, i, s) => i + s.length), 'a,b;c'.split(/[,;]/).join('|'), 'abc'.split(/(b)/).join('|'), 'abc'.split(/(?:)/).length, 'test'.split(/(?:)/, 2).join());
            print([...'a1b22'.matchAll(/\d+/g)].map(m => m[0] + '@' + m.index).join(), 'a1b22'.match(/\d+/g).join(), 'abc'.match(/z/g), 'abc'.search(/c/), 'x'.match(/(y)?/)[1]);
            var r = /a/y; print(r.test('ba'), r.lastIndex, (r.lastIndex = 1, r.test('ba')), r.lastIndex); try { new RegExp('(') } catch (e) { print(e) } try { new RegExp('a', 'gg') } catch (e) { print(e) }
            print(RegExp.$1, /(\w)(\w)/.test('qz') && RegExp.$2 + RegExp.lastMatch + RegExp['$`'], RegExp.escape('a.b-c'), /a/d.exec('ba').indices[0].join(), /\u{1F600}/u.test('\u{1F600}'), '\u{1F600}'.match(/./gu).length, RegExp.input = 5, RegExp.$_);
            class R extends RegExp { exec(s) { var r = super.exec(s); if (r) r[0] = 'Z'; return r } } print('aa'.replace(new R('a', ''), '<$&>'), typeof new R("b", "")[Symbol.match]("ab"));
            print(/a/.flags, /a/gimsuyd.flags, RegExp.prototype.source, RegExp.prototype.global, RegExp.prototype.toString());
            print('x'.match('x').index, 'a.b'.search('.'), /[/]\n/.source, new RegExp('\n').source, RegExp(/a/g).flags, new RegExp(/a/g, 'i').flags, 'aXbX'.replaceAll(/x/gi, '-'), 'abcba'.replace(/(?<named>b)/g, '($<named)'));
            "#,
        &[
            "1 a[cBca]a[cbcaBca] true /a\\/b/gim \\/ (?:)",
            "2024-05|2024|05 3 on 2024-05  2024 05 3 0,1,2,index,input,groups",
            "05/2024$3$ 345 a|b|c a|b|c 3 t,e",
            "1@1,22@3 1,22 null 2 undefined",
            "false 0 true 2",
            "SyntaxError: Invalid regular expression: /(/: Unterminated group",
            "SyntaxError: Invalid flags supplied to RegExp constructor 'gg'",
            " zqz \\x61\\.b\\x2dc 1,2 true 1 5 5",
            "<Z>a object",
            " dgimsuy (?:) undefined /(?:)/",
            "0 0 [/]\\n \\n g i a-b- a($<named)c($<named)a",
        ],
    );
}

#[test]
fn spread_and_rest_keep_the_order() {
    check(
        r#"
            (function () {
              function f() { return arguments.length + ':' + Array.prototype.join.call(arguments) }
              print(f(...[1, 2], 3, ...'ab', ...new Set([5, 5, 6])), [...'\u{1F600}a'].length, [0, ...[1, , 3], 4].join());
              let o = { a: 1, ...{ b: 2, a: 3 }, ...null, ...'hi', get c() { return 9 } }; print(Object.keys(o).join(), o.a, o[1]);
              print(Math.max(...[3, 9, 2]), new Date_(...[1, 2]).s); function Date_(a, b) { this.s = a + b }
              let m = new Map([[1, 'a'], [2, 'b']]); print([...m].join('|'), [...m.keys()].join(), [...m.entries()][1][1]);
              try { f(...5) } catch (e) { print(e.name) } try { f(...undefined) } catch (e) { print(e.name) }
              (function (a, b) { arguments[0] = 9; print(a, arguments[0], arguments.length, typeof arguments, String(arguments)) })(1);
              (function (a) { 'use strict'; arguments[0] = 9; print(a) })(1); print(((...r) => r.length)(1, 2, 3), (function (a, ...r) { return r.length })(1));
            })();
            "#,
        &[
            "7:1,2,3,a,b,5,6 2 0,1,,3,4",
            "0,1,a,b,c 3 i",
            "9 3",
            "1,a|2,b 1,2 b",
            "TypeError",
            "TypeError",
            "9 9 1 object [object Arguments]",
            "1",
            "3 0",
        ],
    );
}

#[test]
fn templates_join_and_tag() {
    check(
        r#"
            (function () {
              let a = 1, o = { toString() { return 'str' }, valueOf() { return 5 } }; print(`a${a}b${o}c${1 + 1}`, `${''}`, o + '');
              function tag(s, ...v) { return s.raw.join('|') + '/' + s.map(x => x && x.length).join('|') + '/' + v.join() + Object.isFrozen(s) }
              print(tag`x\n${1}\u{41}${2}`, tag`\unicode`);
              function same() { return (s => s)`a` } print(same() === same(), same() === (s => s)`a`);
              try { `${Symbol('q')}` } catch (e) { print(e) }
              print(String.raw`a\n${1}b`, { m(s) { return this.k + s[0] }, k: 'k' }.m`t`);
            })();
            "#,
        &[
            "a1bstrc2  5",
            "x\\n|\\u{41}|/2|1|/1,2true \\unicode//true",
            "true false",
            "TypeError: Cannot convert a Symbol value to a string",
            "a\\n1b kt",
        ],
    );
}
