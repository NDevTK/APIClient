//! Scripts and what they print, run three ways that must not differ: in one go; with a rest after every instruction, a
//! trace at every rest and the frame written away and read back; and as two worlds of one fork taken at each rest in
//! turn. Every expected line is what the C engine prints, but for the wording of an error, which is V8's.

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
    let mut world = World::new(&heap());
    let interpreter = Interpreter::new(store);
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
            renderer_js::make(interpreter.store, code, 1);
            false
        }
        Rest::Done(_) => true,
        rest => panic!("the script ended in {rest:?}"),
    }
}

fn check(source: &str, expected: &[&str]) {
    let store = Store::new();
    let (mut world, _) = begin(&store, source);
    let mut interpreter = Interpreter::new(&store);
    assert!(matches!(
        finish(&mut interpreter, &mut world, 1000),
        Rest::Done(_)
    ));
    assert_eq!(interpreter.printed, expected, "in one go");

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
        interpreter.printed, expected,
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
    assert_eq!(one.printed, expected, "the first of two worlds in turn");
    assert_eq!(two.printed, expected, "the second of two worlds in turn");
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
            var e; try { k() } catch (x) { e = x } e.message = e; print(e);
            var first = e, last = e;
            for (let i = 0; i < 1000; i++) { try { k() } catch (x) { last.message = x; last = x } }
            print(first);
        })();",
        &[
            "TypeError: Cannot read properties of null (reading 'x')",
            "ReferenceError: undefinedName is not defined undefined",
            "deep",
            "ReferenceError: Cannot access 'q' before initialization",
            "TypeError: Assignment to constant variable.",
            "TypeError: 1 is not a function",
            "TypeError: [object Object]",
            "TypeError: [object Object]",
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
            Rest::Missing(code) => renderer_js::make(&store, code, 100),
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
        var s = known + known + h.slice(1) + '!' + h, out = s.slice(68, 90), whole = s, plain = known + known; s[80];
        out[3]; whole.charCodeAt(75);",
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
        &[&["18 unknown(s) a"], &["10 unknown(s) a"], &["21 unknown(s) b"]],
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
                Rest::Missing(code) => renderer_js::make(&store, code, 100),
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
