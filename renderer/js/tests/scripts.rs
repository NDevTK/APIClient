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
use renderer_js::{finish, finish_within, heap};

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
    match finish_within(interpreter, world, 1, 1) {
        None => false,
        Some(Rest::Done(_)) => true,
        Some(rest) => panic!("the script ended in {rest:?}"),
    }
}

/// What it printed, a line for each new line in it.
fn lines(interpreter: &Interpreter<'_>) -> Vec<String> {
    let all = interpreter.printed.join("\n");
    all.split('\n').map(str::to_owned).collect()
}

fn check_once(source: &str, expected: &[&str]) {
    let store = Store::new();
    let (mut world, _) = begin(&store, source);
    let mut interpreter = Interpreter::new(&store);
    let rest = finish(&mut interpreter, &mut world, 1000);
    assert!(matches!(rest, Rest::Done(_)), "{rest:?}");
    assert_eq!(lines(&interpreter), expected, "in one go");
}

fn check(source: &str, expected: &[&str]) {
    let store = Store::new();
    check_once(source, expected);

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

/// V8's stack trace API, which an address would stand in: the script has none, as one that `setTimeout` is given as a text.
/// Against what Chrome 159 prints for it.
#[test]
fn what_is_read_of_a_variable_before_it_is_written() {
    let expected: Vec<&str> = include_str!("texts/cells.txt").lines().collect();
    check(include_str!("texts/cells.js"), &expected);
}

#[test]
fn the_stack_of_an_error() {
    let expected: Vec<&str> = include_str!("texts/stack.txt").lines().collect();
    check(include_str!("texts/stack.js"), &expected);
}

#[test]
fn of_two_shortest_texts_of_a_number_the_even_one_is_taken() {
    check(
        "print(-3.05255889892578125, 883.61694335937500 / 1, 88.363616943359375 * 10, 719.54180908203125, 1845.61309814453125);
         print(2 ** -24, 1e23, 5e-324, 2 ** 60, 1.7976931348623157e308, (3.05255889892578125).toExponential());",
        &[
            "-3.0525588989257812 883.616943359375 883.6361694335938 719.5418090820312 1845.6130981445312",
            "5.960464477539063e-8 1e+23 5e-324 1152921504606847000 1.7976931348623157e+308 3.0525588989257812e+0",
        ],
    );
}

#[test]
fn a_text_is_found_in_another_wherever_it_begins() {
    check_once(include_str!("texts/found.js"), &["1200"]);
}

#[test]
fn an_order_that_the_table_has_not_is_refused_by_name() {
    let store = Store::new();
    let source = "new Intl.Collator('ko-u-co-searchjl'); new Intl.Collator('ja-u-co-unihan')";
    let (mut world, _) = begin(&store, source);
    let rest = finish(&mut Interpreter::new(&store), &mut world, 1000);
    assert!(
        matches!(&rest, Rest::Gap(gap) if gap.contains("by their radicals")),
        "{rest:?}"
    );
}

/// As `a_locale_says_what_chrome_says_of_it`.
#[test]
fn codes_have_the_names_that_chrome_gives_them() {
    let expected: Vec<&str> = include_str!("texts/names.txt").lines().collect();
    check(include_str!("texts/names.js"), &expected);
}

/// As `a_locale_says_what_chrome_says_of_it`.
#[test]
fn temporal_and_its_texts_are_those_of_chrome() {
    let expected: Vec<&str> = include_str!("texts/temporal.txt").lines().collect();
    check(include_str!("texts/temporal.js"), &expected);
}

/// As `a_locale_says_what_chrome_says_of_it`.
#[test]
fn an_array_is_opened_and_closed_as_in_chrome() {
    let expected: Vec<&str> = include_str!("texts/queues.txt").lines().collect();
    check(include_str!("texts/queues.js"), &expected);
}

/// What a script takes of a path's work.
fn turns_of(interpreter: &mut Interpreter<'_>, source: &str, quantum: u32) -> Vec<u64> {
    let store = interpreter.store;
    let (mut world, _) = begin(store, source);
    let mut turns = Vec::new();
    loop {
        let mut work = Work::new(quantum);
        let path = world.anchor();
        let rest = interpreter.run(&mut world.mem, &mut world.stack, path, &mut work);
        turns.push(work.charged());
        match rest {
            Rest::Quantum => {}
            Rest::Full => world.collect(),
            Rest::Missing(code) => renderer_js::make(store, code, 1 << 20).expect("built"),
            Rest::Pattern(id) => renderer_js::pattern::make(store, id, 1 << 20),
            Rest::Done(_) => return turns,
            rest => panic!("{rest:?}"),
        }
    }
}

fn work_of(source: &str) -> u64 {
    let turns = turns_of(&mut Interpreter::new(&Store::new()), source, 1 << 16);
    turns.iter().sum()
}

#[test]
fn a_turn_ends_with_what_an_instruction_costs() {
    // The instruction that asks for a pattern first pays for it, also where another path had it made.
    let regexp = |i: u32| format!("/abcdefghijklmnopqrstuvwxyz{i}/;");
    let one = work_of(&regexp(10));
    let all: String = (10..60).map(regexp).collect();
    let store = Store::new();
    turns_of(&mut Interpreter::new(&store), &all, 100);
    let most = turns_of(&mut Interpreter::new(&store), &all, 100);
    let most = most.into_iter().max().expect("a turn");
    assert!(most < 100 + one, "{most} units, where a pattern is {one}");
}

/// What a built-in does in one step where it may is what its machine does, in as much work and in the same turns.
#[test]
fn a_built_in_of_one_step_does_what_its_machine_does() {
    let source = include_str!("texts/quick.js");
    let expected: Vec<&str> = include_str!("texts/quick.txt").lines().collect();
    let store = Store::new();
    for quantum in [1 << 16, 1000, 7] {
        let [ours, machines] = [false, true].map(|by_machines| {
            let mut interpreter = Interpreter::new(&store);
            // What each run finds made is the same.
            turns_of(&mut interpreter, source, 1 << 16);
            interpreter.printed.clear();
            interpreter.by_machines = by_machines;
            let turns = turns_of(&mut interpreter, source, quantum);
            assert_eq!(lines(&interpreter), expected, "in turns of {quantum}");
            turns
        });
        assert_eq!(ours, machines, "in turns of {quantum}");
    }
}

/// A queue is emptied in as much work for each element however many it has.
#[test]
fn taking_the_first_element_costs_the_same_of_any_array() {
    for take in ["q.shift()", "q.splice(0, 1)"] {
        let of = |count: u32| {
            work_of(&format!(
                "var q = Array.from({{ length: {count} }}, (_, i) => i); while (q.length) {take};"
            ))
        };
        let (few, many) = (of(4_000), of(8_000));
        assert!(many < few * 21 / 10, "{take}: {few} and {many}");
    }
}

/// As `a_locale_says_what_chrome_says_of_it`.
#[test]
fn a_text_is_segmented_as_in_chrome() {
    let expected: Vec<&str> = include_str!("texts/segmenter.txt").lines().collect();
    check(include_str!("texts/segmenter.js"), &expected);
}

/// Made by Chrome 159, which printed the lines of `texts/locale.txt`.
#[test]
fn a_locale_says_what_chrome_says_of_it() {
    let expected: Vec<&str> = include_str!("texts/locale.txt").lines().collect();
    check(include_str!("texts/locale.js"), &expected);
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

/// What a page wrote itself is known, whatever text it is joined with: no path is asked for it.
#[test]
fn a_unit_that_the_page_wrote_is_known() {
    let store = Store::new();
    let (mut world, _) = begin(
        &store,
        "var h = unknown('location.hash', 'ab'), s = '/x' + h + '-z';
        print(s[0] === '/', s.charCodeAt(1), s.at(-1), s.charAt(0), s.slice(0, 2), s.slice(-2), s.startsWith('/x'));",
    );
    let mut interpreter = Interpreter::new(&store);
    let end = finish(&mut interpreter, &mut world, 1);
    assert!(matches!(end, Rest::Done(_)), "{end:?}");
    assert_eq!(interpreter.printed, ["true 120 z / /x -z true"]);
}

#[test]
fn a_text_says_which_units_came_from_an_unknown() {
    let store = Store::new();
    let (mut world, _) = begin(
        &store,
        "var h = unknown('location.hash', '#name=world&x=1'), known = 'a long text that nobody else gave, ';
        var s = known + known + h.slice(1) + '!' + h, out = s.slice(68, 90), whole = s, plain = known + known;
        s.lastIndexOf('~~'); out.lastIndexOf('~~'); whole.lastIndexOf('~~');",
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

/// The text at hand is evaluated, with the names around it, and the path says that it took it.
#[test]
fn a_text_from_outside_is_evaluated() {
    let store = Store::new();
    let (mut world, _) = begin(
        &store,
        "var h = unknown('location.hash', 'var mine = near + 1; mine * 2');
        (function (near) { print(eval(h), mine); with ({ near: 5 }) print(eval(h), mine); })(2);
        print((0, eval)(unknown('q', 'typeof mine')), eval(unknown('n', 7)));",
    );
    let mut interpreter = Interpreter::new(&store);
    let end = finish(&mut interpreter, &mut world, 1);
    assert!(matches!(end, Rest::Done(_)), "{end:?}");
    assert_eq!(
        lines(&interpreter),
        ["6 3", "12 6", "undefined unknown(n) 7"]
    );
    let path = world.anchor::<Path>();
    let assumed = renderer_js::assumed::words(world.mem.get(path).assumed);
    assert_eq!(
        assumed.collect::<Vec<_>>(),
        ["a text from outside is evaluated"]
    );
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
    // A text is not null, whatever it is.
    worlds(
        "var u = unknown('s', 'a'), l = 0;
        if (u === 'b') l += 1; if (u !== 'b') l += 2; if ('b' === u) l += 4; if (u == null) l += 8; if (u != null) l += 16;
        print(l, u);",
        &[&["18 unknown(s) a"], &["21 b"]],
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
fn a_script_runs_behind_another_one() {
    let sources = [
        "let a = 1; print((() => this === globalThis)(), typeof b);",
        "let b = 2; print((() => this === globalThis)(), a, b); if (a > b) import('./never.js');",
        "print('never'); let a;",
    ];
    let store = Store::new();
    let (mut world, _) = begin(&store, sources[0]);
    let mut interpreter = Interpreter::new(&store);
    let mut ends = Vec::new();
    for source in &sources[1..] {
        ends.push(finish(&mut interpreter, &mut world, 1000));
        let code = compiler::compile(&store, source).expect("a script that is read");
        let path = world.anchor();
        interpreter.enter(&mut world.mem, &mut world.stack, path, code);
    }
    assert!(ends.iter().all(|end| matches!(end, Rest::Done(_))));
    let Rest::Thrown(error) = finish(&mut interpreter, &mut world, 1000) else {
        panic!("a name is declared once");
    };
    assert_eq!(
        interpreter.show(&world.mem, error),
        "SyntaxError: Identifier 'a' has already been declared"
    );
    assert_eq!(interpreter.printed, ["true undefined", "true 1 2"]);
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
fn a_name_is_looked_for_after_its_value_as_in_chrome() {
    check(
        r#"
function a() { x = eval("var x = 1; 2"); return typeof x; } print(a(), globalThis.x);
function b() { y += eval("var y = 1; 2"); return y; } globalThis.y = 10; print(b(), y);
function c() { [q = 5] = [eval("var q = 1; undefined")]; return q; } print(c(), typeof globalThis.q);
var o = {}; with (o) { r = (o.r = 1, 7); } print(o.r, typeof globalThis.r);
var o = {}; with (o) { (r3 = (o.r3 = 1, undefined), r3); } print(o.r3, "r3" in globalThis);
var o = { m() { return this === o; } }; with (o) { print(m((delete o.m, 1))); }
var o = { t: 1 }; with (o) { var t = (delete o.t, 3); } print(o.t, globalThis.t);
var o = { t2: 1 }; with (o) { for (t2 of [(delete o.t2, 3)]); } print(o.t2, globalThis.t2);
var o = {}; with (o) { ({ a: r2 = (o.r2 = 1, 8) } = {}); } print(o.r2, typeof globalThis.r2);
var o = { w: 1 }; with (o) { w += (delete o.w, 5); } print(o.w, globalThis.w);
var o = { w5: 1 }; with (o) { typeof w5; w5 ||= 3; w5 &&= (delete o.w5, 5); } print(o.w5, globalThis.w5);
"#,
        &[
            "number undefined",
            "12 10",
            "5 undefined",
            "7 undefined",
            "undefined false",
            "true",
            "undefined 3",
            "undefined 3",
            "8 undefined",
            "undefined 6",
            "undefined 5",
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
fn a_with_asks_its_object_as_chrome_does() {
    check(
        r#"
var log = []; var p = new Proxy({ z: 1, f() { return 1; } }, { has(t, k) { log.push("has " + String(k)); return k in t; }, get(t, k) { log.push("get " + String(k)); return t[k]; }, set(t, k, v) { log.push("set " + String(k)); t[k] = v; return true; }, deleteProperty(t, k) { log.push("del " + String(k)); return delete t[k]; }, defineProperty(t, k, d) { log.push("def " + String(k)); return Reflect.defineProperty(t, k, d); }, getOwnPropertyDescriptor(t, k) { log.push("desc " + String(k)); return Reflect.getOwnPropertyDescriptor(t, k); } });
function show(n, f) { log = []; var r; try { r = f(); } catch (e) { r = e.name + " " + e.message; } print(n, String(r), log.join()); }
with (p) {
  show("strict get", function () { "use strict"; return z; });
  show("strict put", function () { "use strict"; z = 2; });
  show("strict typeof", function () { "use strict"; return typeof z; });
  show("add", function () { z += 1; });
  show("inc", function () { z++; });
  show("strict inc", function () { "use strict"; z++; });
  show("logical", function () { z ||= 1; });
  show("call", function () { return f(); });
  show("delete", function () { return delete z; });
}
function gone(strict, act) {
  var o = { z: 1, get [Symbol.unscopables]() { delete o.z; return undefined; } };
  with (o) return eval("(function () { " + strict + act + " })()") + " " + ("z" in o);
}
for (let strict of ["", "'use strict'; "]) for (let act of ["return z", "return typeof z", "z = 3", "z += 1", "z++"])
  try { print(strict, act, gone(strict, act)); } catch (e) { print(strict, act, e.name, e.message); }
function gone2(strict, act) {
  var o = { z: 1, gone() { delete o.z; return 5; } };
  with (o) return eval("(function () { " + strict + act + " })()") + " " + ("z" in o);
}
for (let strict of ["", "'use strict'; "]) for (let act of ["z = gone()", "z += gone()"])
  try { print(strict, act, gone2(strict, act)); } catch (e) { print(strict, act, e.name, e.message); }
"#,
        &[
            "strict get 1 has z,get Symbol(Symbol.unscopables),get z",
            "strict put undefined has z,get Symbol(Symbol.unscopables),set z",
            "strict typeof number has z,get Symbol(Symbol.unscopables),get z",
            "add undefined has z,get Symbol(Symbol.unscopables),get z,has z,get Symbol(Symbol.unscopables),set z",
            "inc undefined has z,get Symbol(Symbol.unscopables),get z,has z,get Symbol(Symbol.unscopables),set z",
            "strict inc undefined has z,get Symbol(Symbol.unscopables),get z,has z,get Symbol(Symbol.unscopables),set z",
            "logical undefined has z,get Symbol(Symbol.unscopables),get z",
            "call 1 has f,get Symbol(Symbol.unscopables),get f",
            "delete true has z,get Symbol(Symbol.unscopables),del z",
            " return z undefined false",
            " return typeof z undefined false",
            " z = 3 undefined true",
            " z += 1 undefined false",
            " z++ undefined false",
            "'use strict';  return z undefined false",
            "'use strict';  return typeof z undefined false",
            "'use strict';  z = 3 undefined true",
            "'use strict';  z += 1 undefined false",
            "'use strict';  z++ undefined false",
            " z = gone() undefined false",
            " z += gone() undefined false",
            "'use strict';  z = gone() undefined false",
            "'use strict';  z += gone() undefined false",
        ],
    );
}

#[test]
fn an_assignment_to_a_call_throws_after_the_call() {
    check(
        r#"
function f(){ print("f"); return 1; }
try { f() = (print("v"), 2); } catch (e) { print(e.name, e.message); }
try { f() += (print("v"), 2); } catch (e) { print(e.name, e.message); }
try { f()++; } catch (e) { print(e.name, e.message); }
try { --f(); } catch (e) { print(e.name, e.message); }
try { for (f() of [1]) {} } catch (e) { print(e.name, e.message); }
try { for (f() in {a:1}) {} } catch (e) { print(e.name, e.message); }
try { eval("f() ||= 1") } catch (e) { print(e.name, e.message); }
try { eval("[f()] = [1]") } catch (e) { print(e.name, e.message); }
try { eval("'use strict'; f() = 1") } catch (e) { print(e.name, e.message); }
"#,
        &[
            "f",
            "ReferenceError Invalid left-hand side in assignment",
            "f",
            "ReferenceError Invalid left-hand side in assignment",
            "f",
            "ReferenceError Invalid left-hand side expression in postfix operation",
            "f",
            "ReferenceError Invalid left-hand side expression in prefix operation",
            "f",
            "ReferenceError Invalid left-hand side in for-loop",
            "f",
            "ReferenceError Invalid left-hand side in for-loop",
            "SyntaxError Invalid left-hand side in assignment",
            "SyntaxError Invalid destructuring assignment target",
            "SyntaxError Invalid left-hand side in assignment",
        ],
    );
}

#[test]
fn an_eval_declares_where_it_stands() {
    check(
        r#"
try { eval("let a1 = 1; var a1"); } catch (e) { print(e.name, e.message); }
eval("let only = 1; const c = 2; class K {}"); print(typeof only, typeof c, typeof K);
function s() { var r = []; for (let i = 0; i < 3; i++) eval("r.push(() => i)"); return r.map(f => f()); } print(s());
function t(o) { with (o) { (function () { v = 4; })(); eval("var v = 5"); return [v, o.v]; } } print(t({ v: 1 }), t({}));
var log = []; var p = new Proxy({ z: 1 }, { has(t, k) { log.push("has " + String(k)); return k in t; }, get(t, k) { log.push("get " + String(k)); return t[k]; } });
with (p) { z; z = 2; typeof z; } print(log.join());
with ({ get g() { return this.n; }, n: 8 }) print(g);
try { with (null) { } } catch (e) { print(e.name, e.message); }
function u() { try { eval("throw new Error('in')"); } catch (e) { return e.message; } finally { eval("var after = 1"); print(after); } } print(u());
function w(a) { arguments[0] = 9; return eval("a"); } print(w(1));
print(eval("1; if (true) { 2; } var q1"), eval("do { 3; break; } while (0)"), eval("{}"), eval("({a:1})").a);
function* gen() { var k = 1; yield eval("k + 1"); eval("var k2 = 7"); yield k2; } print([...gen()]);
print(new Function("a", "b", "return a + b")(1, 2), Function("return typeof hidden")());
(function () { "use strict"; try { eval("undeclared = 1"); } catch (e) { print(e.name, e.message); } try { eval("with({}){}"); } catch (e) { print(e.name, e.message); } })();
var x2 = "outer"; (() => { var x2 = "inner"; var ev = eval; print(eval("x2"), ev("x2"), (0, eval)("x2"), eval?.("x2")); })();
"#,
        &[
            "SyntaxError Identifier 'a1' has already been declared",
            "undefined undefined undefined",
            "0,1,2",
            "5,5 5,",
            "has z,get Symbol(Symbol.unscopables),get z,has z,get Symbol(Symbol.unscopables),has z,get Symbol(Symbol.unscopables),get z",
            "8",
            "TypeError Cannot convert undefined or null to object",
            "1",
            "in",
            "9",
            "2 3 undefined 1",
            "2,7",
            "3 undefined",
            "ReferenceError undeclared is not defined",
            "SyntaxError Strict mode code may not include a with statement",
            "inner outer outer outer",
        ],
    );
}

#[test]
fn an_eval_sees_the_names_around_it() {
    check(
        r#"
print((0,eval)("this")===globalThis, (0,eval)("var gg=3; gg+1"), gg);
function f(a) { var b = 2; let c = 3; eval("var d = a + b + c; a = 10"); print(d, a); return function () { return eval("d + b"); }; }
print(f(1)());
function g() { "use strict"; eval("var z = 1"); return typeof z; } print(g());
var x = 1; function h(s) { eval(s); return x; } print(h("var x = 2"), h(""), x);
function k() { var o = { x: 5, m() { return this === o; } }; with (o) { x = 6; var y = x; print(m(), typeof x, typeof nono); } print(o.x, y, delete o.x); } k();
class A { #p = 7; t() { return eval("this.#p + (() => eval('this.#p'))()"); } } print(new A().t());
class B { constructor(v) { this.v = v; } get w() { return this.v; } } class C extends B { constructor() { eval("super(4)"); this.q = eval("new.target === C"); } r() { return eval("super.w"); } } print(new C().v, new C().q, new C().r());
try { (function () { let q; { eval("var q"); } })(); } catch (e) { print(e.name, e.message); }
print((function () { return eval("arguments.length"); })(1, 2, 3), eval(...["1+1"]), eval(5), eval("function ff(){return 9}; ff()"), ff());
print((function () { eval("function in1(){return 'in'}"); return in1() + delete in1 + typeof in1; })());
print((function f2() { eval("var f2 = 1"); return f2; })());
with ({ [Symbol.unscopables]: { print: true }, print: 1 }) print("unscoped");
for (var i = 0; i < 2; i++) { let j = i; print(eval("j*2")); }
print((function(a = eval("var hid = 3"), b = hid) { return b; })());
"#,
        &[
            "true 4 3",
            "6 10",
            "8",
            "undefined",
            "2 1 1",
            "true number undefined",
            "6 6 true",
            "14",
            "4 true 4",
            "SyntaxError Identifier 'q' has already been declared",
            "3 2 5 9 9",
            "intrueundefined",
            "1",
            "unscoped",
            "0",
            "2",
            "3",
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
fn bytes_are_read_from_and_written_as_text() {
    check(
        r#"
            var A=Uint8Array; for (var f of [()=>A.fromHex("0aFf"), ()=>A.fromHex(1), ()=>A.fromBase64("AQID"), ()=>A.fromBase64("AQ=="), ()=>A.fromBase64("AQ"), ()=>A.fromBase64(" A Q ="), ()=>A.fromBase64("AR=="), ()=>A.fromBase64("AR==",{lastChunkHandling:"strict"}), ()=>A.fromBase64("AQ",{lastChunkHandling:"strict"}), ()=>A.fromBase64("AQIDBA",{lastChunkHandling:"stop-before-partial"}), ()=>A.fromBase64("-_-_"), ()=>A.fromBase64("-_-_",{alphabet:"base64url"}), ()=>A.fromBase64("a",{alphabet:"x"}), ()=>A.fromBase64("a",{lastChunkHandling:"x"}), ()=>A.fromBase64("AQ==A"), ()=>A.fromBase64("AQID=" ), ()=>A.fromBase64("=" ), ()=>A.fromBase64(5), ()=>A.fromBase64("a",5), ()=>new A([1,2]).toBase64(), ()=>new A([1,2]).toBase64({omitPadding:true}), ()=>new A([251,255]).toBase64({alphabet:"base64url"}), ()=>new A([1,255]).toHex(), ()=>JSON.stringify(new A(2).setFromHex("010203")), ()=>JSON.stringify(new A(2).setFromBase64("AQIDBA")), ()=>JSON.stringify(new A(4).setFromBase64("AQIDBA")), ()=>JSON.stringify(new A(5).setFromBase64("AQIDBA",{lastChunkHandling:"stop-before-partial"})), ()=>new Int8Array(1).toHex.call(new Int8Array(1)), ()=>A.prototype.toHex.call(new Int8Array(1)), ()=>{var a=new A(3);try{a.setFromHex("01zz")}catch(e){return a+String(e)}}, ()=>{var a=new A(4);try{a.setFromBase64("AQID!!")}catch(e){return a+String(e)}}, ()=>A.prototype.setFromHex.call(1), ()=>A.fromBase64("AQI=\\n"), ()=>A.fromBase64("AQI",{}).length]) try { print("ok", String(f())) } catch (e) { print(String(f).slice(4), e) }
            "#,
        &[
            "ok 10,255",
            "A.fromHex(1) TypeError: input argument must be a string",
            "ok 1,2,3",
            "ok 1",
            "ok 1",
            "A.fromBase64(\" A Q =\") SyntaxError: Found a character that cannot be part of a valid base64 string.",
            "ok 1",
            "A.fromBase64(\"AR==\",{lastChunkHandling:\"strict\"}) SyntaxError: The base64 input terminates with non-zero padding bits.",
            "A.fromBase64(\"AQ\",{lastChunkHandling:\"strict\"}) SyntaxError: The base64 input terminates with a single character, excluding padding (=).",
            "ok 1,2,3",
            "A.fromBase64(\"-_-_\") SyntaxError: Found a character that cannot be part of a valid base64 string.",
            "ok 251,255,191",
            "A.fromBase64(\"a\",{alphabet:\"x\"}) TypeError: invalid option x",
            "A.fromBase64(\"a\",{lastChunkHandling:\"x\"}) TypeError: invalid option x",
            "A.fromBase64(\"AQ==A\") SyntaxError: Found a character that cannot be part of a valid base64 string.",
            "A.fromBase64(\"AQID=\" ) SyntaxError: Found a character that cannot be part of a valid base64 string.",
            "A.fromBase64(\"=\" ) SyntaxError: Found a character that cannot be part of a valid base64 string.",
            "A.fromBase64(5) TypeError: input argument must be a string",
            "A.fromBase64(\"a\",5) TypeError: invalid_argument",
            "ok AQI=",
            "ok AQI",
            "ok -_8=",
            "ok 01ff",
            "ok {\"read\":4,\"written\":2}",
            "ok {\"read\":0,\"written\":0}",
            "ok {\"read\":6,\"written\":4}",
            "ok {\"read\":4,\"written\":3}",
            "new Int8Array(1).toHex.call(new Int8Array(1)) TypeError: Cannot read properties of undefined (reading 'call')",
            "A.prototype.toHex.call(new Int8Array(1)) TypeError: Method Uint8Array.prototype.toHex called on incompatible receiver [object Int8Array]",
            "ok 1,0,0SyntaxError: Input string must contain hex characters in even length",
            "ok 1,2,3,0SyntaxError: Found a character that cannot be part of a valid base64 string.",
            "A.prototype.setFromHex.call(1) TypeError: this is not a typed array.",
            "A.fromBase64(\"AQI=\\\\n\") SyntaxError: Found a character that cannot be part of a valid base64 string.",
            "ok 2",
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
              let P = new Proxy(class { constructor() { this.t = new.target } }, {}); print(new P().t === P);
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
            "true",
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
fn iterator_helpers() {
    check(
        r#"
            function t(f){try{print('ok',String(f()))}catch(e){print(String(f).slice(4),e)}}
            function I(a){var i=0;return {__proto__:Iterator.prototype,next(){print('n');return i<a.length?{value:a[i++]}:{done:true}},return(){print('ret');return {}}}}
            t(()=>I([1,null,undefined,'a']).join()); t(()=>I([1,2]).join('-')); t(()=>I([1,Symbol()]).join()); t(()=>I([1]).join(Symbol())); t(()=>I([]).join({toString(){print('ts');return 'x'}})); t(()=>Iterator.prototype.join.call(1)); 
            t(()=>I([1,NaN,3]).includes(NaN)); t(()=>I([1,2,3]).includes(1,1)); t(()=>I([1]).includes(1,'0')); t(()=>I([1]).includes(1,-1)); t(()=>I([1]).includes(1,1.5)); t(()=>I([1]).includes(1,Infinity)); t(()=>I([1]).includes(1,-Infinity)); t(()=>I([1]).includes(1,NaN)); t(()=>I([1]).includes(1,{valueOf(){return 0}})); t(()=>Iterator.prototype.includes.call(1)); t(()=>I([-0]).includes(0));t(()=>I([[1]]).join()); var a=[1];a[1]=a; t(()=>I(a).join('|')); t(()=>Iterator.prototype.join.length+Iterator.prototype.includes.length);t(()=>Object.getOwnPropertyDescriptor(Iterator.prototype,'constructor').set.name+Object.getOwnPropertyDescriptor(Iterator.prototype,Symbol.toStringTag).set.name);
            var o={__proto__:Iterator.prototype}; t(()=>{o.constructor=1;o[Symbol.toStringTag]=2;return JSON.stringify(Object.getOwnPropertyDescriptors(o))}); t(()=>{'use strict';Iterator.prototype[Symbol.toStringTag]=1}); t(()=>{'use strict';Iterator.prototype.constructor=1}); t(()=>{Iterator.prototype.constructor=1}); t(()=>Object.getOwnPropertyDescriptor(Iterator.prototype,'constructor').set.call(1,1)); t(()=>Iterator.prototype[Symbol.dispose].name+Iterator.prototype[Symbol.dispose].call(I([])));
            t(()=>Iterator.from(5)); t(()=>Iterator.from({[Symbol.iterator](){return 1}})); t(()=>Iterator.from('ab').toArray()); t(()=>Iterator.from({next(){return {done:true}}}).toArray().length); t(()=>Iterator.from({next:1}).next()); t(()=>Object.getPrototypeOf(Iterator.from({next:1})).next.call(1)); t(()=>Object.getPrototypeOf(Iterator.from({next:1})).return.call({})); t(()=>[...Iterator.concat([1],new Set([2]))]); t(()=>[...Iterator.concat({[Symbol.iterator](){return 1}})]); t(()=>Iterator.concat({[Symbol.iterator]:1})); t(()=>I([1]).flatMap(x=>1).next()); t(()=>I([1]).flatMap(x=>({[Symbol.iterator](){return 5}})).next()); t(()=>I([1]).map(x=>{throw 5}).next()); t(()=>[...I([1,2,3]).take(2)]); t(()=>[...I([1,2,3]).drop(1).filter(x=>x>2)]);
            t(()=>Iterator.zip([[1,2],[3]]).toArray().join('|')); t(()=>Iterator.zip([[1,2],[3]],{mode:'longest'}).toArray().join('|')); t(()=>Iterator.zip([[1,2],[3]],{mode:'longest',padding:[8,9]}).toArray().join('|')); t(()=>JSON.stringify(Iterator.zipKeyed({a:[1,2],b:[3]},{mode:'longest',padding:{b:7}}).toArray())); t(()=>Iterator.zip([I([1,2]),I([1])],{mode:'strict'}).toArray()); t(()=>Iterator.zip([I([1]),I([1,2])],{mode:'strict'}).toArray()); t(()=>Iterator.zip([I([1]),1])); t(()=>Iterator.zipKeyed({a:I([1]),b:1})); t(()=>Iterator.zipKeyed(1)); t(()=>Iterator.zip([],{mode:1})); t(()=>Iterator.zip([],{mode:'longest',padding:1})); t(()=>Iterator.zipKeyed({},{mode:'x'}));
            "#,
        &[
            "n",
            "n",
            "n",
            "n",
            "n",
            "ok 1,,,a",
            "n",
            "n",
            "n",
            "ok 1-2",
            "n",
            "n",
            "ret",
            "I([1,Symbol()]).join() TypeError: Cannot convert a Symbol value to a string",
            "ret",
            "I([1]).join(Symbol()) TypeError: Cannot convert a Symbol value to a string",
            "ts",
            "n",
            "ok ",
            "Iterator.prototype.join.call(1) TypeError: Iterator.prototype.join called on non-object",
            "n",
            "n",
            "ret",
            "ok true",
            "n",
            "n",
            "n",
            "n",
            "ok false",
            "ret",
            "I([1]).includes(1,'0') TypeError: skippedElements argument must be undefined or an integer",
            "ret",
            "I([1]).includes(1,-1) RangeError: -1 must be positive",
            "ret",
            "I([1]).includes(1,1.5) TypeError: skippedElements argument must be undefined or an integer",
            "n",
            "n",
            "ok false",
            "ret",
            "I([1]).includes(1,-Infinity) RangeError: -Infinity must be positive",
            "ret",
            "I([1]).includes(1,NaN) TypeError: skippedElements argument must be undefined or an integer",
            "ret",
            "I([1]).includes(1,{valueOf(){return 0}}) TypeError: skippedElements argument must be undefined or an integer",
            "Iterator.prototype.includes.call(1) TypeError: Iterator.prototype.includes called on non-object",
            "n",
            "ret",
            "ok true",
            "n",
            "n",
            "ok 1",
            "n",
            "n",
            "n",
            "ok 1|1,",
            "ok 2",
            "ok set constructorset [Symbol.toStringTag]",
            "ok {\"constructor\":{\"value\":1,\"writable\":true,\"enumerable\":true,\"configurable\":true}}",
            "{'use strict';Iterator.prototype[Symbol.toStringTag]=1} TypeError: Cannot assign to read only property 'Symbol(Symbol.toStringTag)' of object '[object Object]'",
            "{'use strict';Iterator.prototype.constructor=1} TypeError: Cannot assign to read only property 'constructor' of object '[object Object]'",
            "{Iterator.prototype.constructor=1} TypeError: Cannot assign to read only property 'constructor' of object '[object Object]'",
            "Object.getOwnPropertyDescriptor(Iterator.prototype,'constructor').set.call(1,1) TypeError: set Iterator.prototype.constructor called on non-object",
            "ret",
            "ok [Symbol.dispose]undefined",
            "Iterator.from(5) TypeError: Iterator.from called on non-object",
            "Iterator.from({[Symbol.iterator](){return 1}}) TypeError: #<Object> is not iterable",
            "ok a,b",
            "ok 0",
            "Iterator.from({next:1}).next() TypeError: number 1 is not a function",
            "Object.getPrototypeOf(Iterator.from({next:1})).next.call(1) TypeError: Method %WrapForValidIteratorPrototype%.next called on incompatible receiver 1",
            "Object.getPrototypeOf(Iterator.from({next:1})).return.call({}) TypeError: Method %WrapForValidIteratorPrototype%.return called on incompatible receiver #<Object>",
            "ok 1,2",
            "[...Iterator.concat({[Symbol.iterator](){return 1}})] TypeError: 1 is not iterable",
            "Iterator.concat({[Symbol.iterator]:1}) TypeError: '1' returned for property 'Symbol(Symbol.iterator)' of object '#<Object>' is not a function",
            "n",
            "ret",
            "I([1]).flatMap(x=>1).next() TypeError: Iterator.prototype.flatMap called on non-object",
            "n",
            "ret",
            "I([1]).flatMap(x=>({[Symbol.iterator](){return 5}})).next() TypeError: #<Object> is not iterable",
            "n",
            "ret",
            "I([1]).map(x=>{throw 5}).next() 5",
            "n",
            "n",
            "ret",
            "ok 1,2",
            "n",
            "n",
            "n",
            "n",
            "ok 3",
            "ok 1,3",
            "ok 1,3|2,",
            "ok 1,3|2,9",
            "ok [{\"a\":1,\"b\":3},{\"a\":2,\"b\":7}]",
            "n",
            "n",
            "n",
            "n",
            "ret",
            "Iterator.zip([I([1,2]),I([1])],{mode:'strict'}).toArray() TypeError: Iterators passed to Iterator.zip in 'strict' mode must have the same length",
            "n",
            "n",
            "n",
            "n",
            "ret",
            "Iterator.zip([I([1]),I([1,2])],{mode:'strict'}).toArray() TypeError: Iterators passed to Iterator.zip in 'strict' mode must have the same length",
            "ret",
            "Iterator.zip([I([1]),1]) TypeError: 1 is not iterable",
            "ret",
            "Iterator.zipKeyed({a:I([1]),b:1}) TypeError: 1 is not iterable",
            "Iterator.zipKeyed(1) TypeError: Iterator.zipKeyed called on non-object",
            "Iterator.zip([],{mode:1}) TypeError: Iterator.zip mode must be 'shortest', 'longest', or 'strict'",
            "Iterator.zip([],{mode:'longest',padding:1}) TypeError: padding called on non-object",
            "Iterator.zipKeyed({},{mode:'x'}) TypeError: Iterator.zipKeyed mode must be 'shortest', 'longest', or 'strict'",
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
fn a_variable_keeps_its_value_where_what_it_waits_for_throws() {
    check(
        r#"
            (async () => {
              let x = 'old'; try { x = await Promise.reject('new') } catch {} print('await', x);
              x = 'old'; try { x = (await Promise.reject('new')).z } catch {} print('member', x);
              x = 'old'; try { x += await Promise.reject('new') } catch {} print('sum', x);
              try { let y = await Promise.reject('new'); print(y) } catch {}
              let one = (function* () { let x = 'old'; try { x = yield } catch {} print('yield', x) })(); one.next(); one.throw('new');
              let two = (function* () { let x = 'old'; try { x = yield* (function* () { yield })() } catch {} print('yield*', x) })(); two.next(); two.throw('new');
              let three = (async function* () { let x = 'old'; try { x = yield } catch {} print('async yield', x) })(); await three.next(); await three.throw('new');
              let four = (function* () { let x = 'old'; try { x = yield } finally { print('return', x) } })(); four.next(); four.return('new');
            })();
            "#,
        &[
            "await old",
            "member old",
            "sum old",
            "yield old",
            "yield* old",
            "async yield old",
            "return old",
        ],
    );
}

/// The compiler has an instruction write the result of an expression into the variable that it is for, so none may write it before it is known
/// not to throw.
#[test]
fn a_variable_keeps_its_value_where_what_it_is_given_throws() {
    let forms = r#"
        x = 5 + E()
        x = a + b + E()
        x = 5 - E()
        x = [1, E()]
        x = [...[1], E()]
        x = [...bad]
        x = {a: 1, b: E()}
        x = {...{a:1}, b: E()}
        x = {[E()]: 1}
        x = 0 || E()
        x = 1 && E()
        x = null ?? E()
        x = 1 ? E() : 2
        x = (1, E())
        x = `a${1}${E()}`
        x = `a${{toString:E}}`
        x = f(1, E())
        x = f(1)(E())
        x = new F(1, E())
        x = new G()
        x = o.g
        x = o[E()]
        x = o?.g
        x = o.f(E())
        x = p.q
        x = q.g
        x = typeof E()
        x = void E()
        x = !E()
        x = -{valueOf:E}
        x = ~{valueOf:E}
        x = +sym
        x = 1 in 2
        x = 1 instanceof 2
        x = later
        x = nowhere
        x = o.s = 5
        x = y = E()
        x += E()
        x += sym
        x = o.v += E()
        x = class { static a = E() }
        x = class extends E() {}
        x = class { [E()]() {} }
        x = class extends 5 {}
        x = tag`a${E()}`
        x = RegExp("(")
        [x, y] = [1, E()]
        ({a: x} = {get a() { return E() }})
        [x = E()] = []
        for (x of [E()]) ;
        for (x of bad) ;
        x = ({ m() { return super.zz.y } }).m()
        x = x + 1 + E()
        x = symo.a++
        x = 1n + 1
        x = 1n / 0n
        x = (void 0)?.a + E()
        x = eval("throw 1")
        x = JSON.parse("{")
        x = (() => E())()
        x = Object.defineProperty(1,"a",{})
        x = Reflect.construct(1)
    "#;
    let page = r#"
        const E = () => { throw new Error('late'); }, tag = () => 1, f = v => v => v, sym = Symbol(), a = 1, b = 'b';
        const o = { get g() { return E(); }, f: a => a, set s(v) { E(); }, v: 1 }, q = Object.create(o), symo = { a: sym };
        const p = new Proxy({}, { get: E }), bad = { [Symbol.iterator]: () => ({ next: E }) };
        function F() {}
        function G() { E(); }
        for (const form of FORMS.trim().split('\n')) {
          const body = `let x = 'kept', y = 'kept'; try { ${form}; } catch { return x === 'kept' && y === 'kept'; } let later = 1;`;
          const holds = [eval(`(function () { ${body} })()`), eval(`(function* () { ${body} })().next().value`)];
          if (!holds.every(Boolean)) print(form.trim(), holds);
        }
        print('done');
    "#;
    check(&page.replace("FORMS", &format!("{forms:?}")), &["done"]);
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
fn keyed_collections_of_every_key() {
    check(
        r#"
            function t(f){try{print('ok',String(f()))}catch(e){print(String(f).slice(4),e)}}
            t(()=>{RegExp.lastMatch=1;'use strict'}); t(()=>RegExp.$1=5); /(a)/.exec('ba'); t(()=>{RegExp.lastMatch=1;return RegExp.lastMatch}); t(()=>{RegExp.$1='z';return RegExp.$1}); t(()=>Object.getOwnPropertyDescriptor(RegExp,'$1').set.name+Object.getOwnPropertyDescriptor(RegExp,'$1').set.length); t(()=>Object.getOwnPropertyDescriptor(RegExp,'input').set.name);t(()=>Object.getOwnPropertyDescriptor(RegExp,'$_').set.name);t(()=>Object.getOwnPropertyDescriptor(RegExp,'lastMatch').set.name+Object.getOwnPropertyDescriptor(RegExp,'$&').set.name+Object.getOwnPropertyDescriptor(RegExp,'$&').get.name);t(()=>Object.getOwnPropertyDescriptor(RegExp,'$1').set.call(3));
            t(()=>new WeakSet().add(1)); t(()=>new WeakMap().set('a',1)); t(()=>new WeakMap([[1,2]])); t(()=>Math.sumPrecise(null)); t(()=>Math.sumPrecise('12'));t(()=>Math.sumPrecise({}));
            print([...new Map([[1n,2],[-5n,1],[1n,3]])].join("|"), [...Map.groupBy([1n,2n,1n],x=>x).keys()].map(x=>typeof x+x).join(), [...new Set([1n,1n])].join(), new Map([[1n,2]]).get(1n), [...new WeakMap().getOrInsert({},"x")].join())
            "#,
        &[
            "ok undefined",
            "ok 5",
            "ok a",
            "ok a",
            "ok set $11",
            "ok set input",
            "ok set $_",
            "ok set lastMatchset $&get $&",
            "ok undefined",
            "new WeakSet().add(1) TypeError: Invalid value used in weak set",
            "new WeakMap().set('a',1) TypeError: Invalid value used as weak map key",
            "new WeakMap([[1,2]]) TypeError: Invalid value used as weak map key",
            "Math.sumPrecise(null) TypeError: Math.sumPrecise called on null or undefined",
            "Math.sumPrecise('12') TypeError: Type of 'Iterator value' must be 'number', found 'string'",
            "Math.sumPrecise({}) TypeError: #<Object> is not iterable",
            "1,3|-5,1 bigint1,bigint2 1 2 x",
        ],
    );
}

#[test]
fn messages_show_values() {
    check(
        r#"
            var U = Uint8Array, P = U.prototype, p=print;
            function t(f){try{p('ok',String(f()))}catch(e){p(String(f).slice(6),e)}}
            class K{}; class L extends U{}
            for (let r of [[],{},new K,new L(1),1,'a',null,undefined,new Map,()=>1,Symbol('q'),new Date(0),{[Symbol.toStringTag]:'Z'},Object.create(null),b=>1,new ArrayBuffer(1),new DataView(new ArrayBuffer(1)), /a/, new Error('x'), Promise.resolve(), function*(){}(), 1n, true, new Proxy({},{}), (function(){return arguments})(), Math, JSON, Object.assign(function(){}, {})]) {
             t(()=>P.at.call(r)); t(()=>Map.prototype.get.call(r)); t(()=>Object.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r)); t(()=>BigInt.asIntN(8,r)); t(()=>BigInt(r)); }
            t(()=>new BigInt64Array([undefined])); t(()=>new BigInt64Array(['x'])); t(()=>new BigInt64Array([1.5])); t(()=>new BigInt64Array(1).fill(1)); t(()=>BigInt(1.5));
            t(()=>Object.seal(new U(1))); t(()=>Object.freeze(new U(0))); t(()=>Object.preventExtensions(new U(1))); t(()=>Object.defineProperty(new U(1), -1, { value: 1 })); t(()=>Object.defineProperty(new U(1), '-0', { value: 1 })); t(()=>Object.defineProperty(new U(1), 0, { value: 1, enumerable:false })); t(()=>{'use strict'; Reflect.set(new U(1),0,1n)}); t(()=>{'use strict'; delete new U(1)[0]}); t(()=>Object.seal(new U(new ArrayBuffer(1,{maxByteLength:2})))); t(()=>Object.preventExtensions(new U(new ArrayBuffer(1,{maxByteLength:2}))));
            "#,
        &[
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver [object Array]",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver [object Array]",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver [object Array]",
            "ok 0",
            "ok 0",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver #<Object>",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver #<Object>",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver #<Object>",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object Object] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object Object] to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver #<K>",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver #<K>",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver #<K>",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object Object] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object Object] to a BigInt",
            "ok 0",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver [object Uint8Array]",
            "ok 1",
            "ok 0",
            "ok 0",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver 1",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver 1",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver 1",
            "gInt.asIntN(8,r) TypeError: Cannot convert 1 to a BigInt",
            "ok 1",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver a",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver a",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver a",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert a to a BigInt",
            "gInt(r) SyntaxError: Cannot convert a to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver null",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver null",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver null",
            "gInt.asIntN(8,r) TypeError: Cannot convert null to a BigInt",
            "gInt(r) TypeError: Cannot convert null to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver undefined",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver undefined",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver undefined",
            "gInt.asIntN(8,r) TypeError: Cannot convert undefined to a BigInt",
            "gInt(r) TypeError: Cannot convert undefined to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver #<Map>",
            "ok undefined",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver #<Map>",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object Map] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object Map] to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver ()=>1",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver ()=>1",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver ()=>1",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert ()=>1 to a BigInt",
            "gInt(r) SyntaxError: Cannot convert ()=>1 to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver Symbol(q)",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver Symbol(q)",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver Symbol(q)",
            "gInt.asIntN(8,r) TypeError: Cannot convert Symbol(q) to a BigInt",
            "gInt(r) TypeError: Cannot convert Symbol(q) to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver [object Date]",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver [object Date]",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver [object Date]",
            "gInt.asIntN(8,r) TypeError: Cannot convert 0 to a BigInt",
            "ok 0",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver #<Object>",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver #<Object>",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver #<Object>",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object Z] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object Z] to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver [object Object]",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver [object Object]",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver [object Object]",
            "gInt.asIntN(8,r) TypeError: Cannot convert object to primitive value",
            "gInt(r) TypeError: Cannot convert object to primitive value",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver b=>1",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver b=>1",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver b=>1",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert b=>1 to a BigInt",
            "gInt(r) SyntaxError: Cannot convert b=>1 to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver #<ArrayBuffer>",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver #<ArrayBuffer>",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver #<ArrayBuffer>",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object ArrayBuffer] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object ArrayBuffer] to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver #<DataView>",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver #<DataView>",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver #<DataView>",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object DataView] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object DataView] to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver [object RegExp]",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver [object RegExp]",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver [object RegExp]",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert /a/ to a BigInt",
            "gInt(r) SyntaxError: Cannot convert /a/ to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver Error: x",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver Error: x",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver Error: x",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert Error: x to a BigInt",
            "gInt(r) SyntaxError: Cannot convert Error: x to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver #<Promise>",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver #<Promise>",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver #<Promise>",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object Promise] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object Promise] to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver [object Generator]",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver [object Generator]",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver [object Generator]",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object Generator] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object Generator] to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver 1",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver 1",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver 1",
            "ok 1",
            "ok 1",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver true",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver true",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver true",
            "ok 1",
            "ok 1",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver #<Object>",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver #<Object>",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver #<Object>",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object Object] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object Object] to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver #<Object>",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver #<Object>",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver #<Object>",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object Arguments] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object Arguments] to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver #<Object>",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver #<Object>",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver #<Object>",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object Math] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object Math] to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver #<Object>",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver #<Object>",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver #<Object>",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert [object JSON] to a BigInt",
            "gInt(r) SyntaxError: Cannot convert [object JSON] to a BigInt",
            "at.call(r) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver function(){}",
            "p.prototype.get.call(r) TypeError: Method Map.prototype.get called on incompatible receiver function(){}",
            "ject.getOwnPropertyDescriptor(Object.getPrototypeOf(P),'length').get.call(r) TypeError: Method get TypedArray.prototype.length called on incompatible receiver function(){}",
            "gInt.asIntN(8,r) SyntaxError: Cannot convert function(){} to a BigInt",
            "gInt(r) SyntaxError: Cannot convert function(){} to a BigInt",
            "w BigInt64Array([undefined]) TypeError: Cannot convert undefined to a BigInt",
            "w BigInt64Array(['x']) SyntaxError: Cannot convert x to a BigInt",
            "w BigInt64Array([1.5]) TypeError: Cannot convert 1.5 to a BigInt",
            "w BigInt64Array(1).fill(1) TypeError: Cannot convert 1 to a BigInt",
            "gInt(1.5) RangeError: The number 1.5 cannot be converted to a BigInt because it is not an integer",
            "ject.seal(new U(1)) TypeError: Cannot seal array buffer views with elements",
            "ok ",
            "ok 0",
            "ject.defineProperty(new U(1), -1, { value: 1 }) TypeError: Invalid typed array index",
            "ject.defineProperty(new U(1), '-0', { value: 1 }) TypeError: Invalid typed array index",
            "ject.defineProperty(new U(1), 0, { value: 1, enumerable:false }) TypeError: Cannot redefine property: 0",
            "use strict'; Reflect.set(new U(1),0,1n)} TypeError: Cannot convert a BigInt value to a number",
            "use strict'; delete new U(1)[0]} TypeError: Cannot delete property '0' of [object Uint8Array]",
            "ject.seal(new U(new ArrayBuffer(1,{maxByteLength:2}))) TypeError: Cannot seal",
            "ject.preventExtensions(new U(new ArrayBuffer(1,{maxByteLength:2}))) TypeError: Cannot prevent extensions",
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
fn sets_are_combined() {
    check(
        r#"
            function t(f){try{print('ok',String(f()))}catch(e){print(String(f).slice(4),e)}}
            var S=Set.prototype, s=new Set([1,2,3]); var show=x=>x instanceof Set?'{'+[...x]+'}':x;
            for (let m of ['union','intersection','difference','symmetricDifference','isSubsetOf','isSupersetOf','isDisjointFrom']) { print(m, show(s[m](new Set([3,4]))), show(s[m](new Set)), show(s[m](new Map([[1,1]]))), show(s[m](new Set([1,2,3,4])))); t(()=>S[m].call(1,s)); t(()=>s[m](1)); t(()=>s[m]([])); t(()=>s[m]({size:NaN})); t(()=>s[m]({size:-1})); t(()=>s[m]({size:1})); t(()=>s[m]({size:1,has(){}})); t(()=>s[m]({size:1,has:1,keys(){}})); t(()=>s[m]({size:1,has(){},keys:1})); t(()=>s[m]({size:1,has(){return true},keys(){return 1}}));t(()=>s[m]({size:1,has(){},keys(){return {next(){return 1}}}}));
             var log=[]; var o={get size(){log.push('size');return 2},get has(){log.push('has');return function(x){log.push('h'+x);return x==2}},get keys(){log.push('keys');return function(){log.push('k');var i=1;return {get next(){log.push('next');return function(){log.push('n');return {done:i>4,value:i++}}},return(){log.push('r');return {}}}}}}; print(show(s[m](o)),log.join()); log=[]; print(show(new Set([9])[m](o)),log.join()); }
            t(()=>new Map([[1,2]]).getOrInsert(1,3)); t(()=>{var m=new Map; return m.getOrInsert(-0,3)+' '+Object.is([...m.keys()][0],0)}); t(()=>new Map().getOrInsertComputed(1,k=>k+1)); t(()=>new Map().getOrInsertComputed(1,2)); t(()=>Map.prototype.getOrInsert.call(1)); t(()=>Map.prototype.getOrInsertComputed.call(1)); t(()=>{var m=new Map; m.getOrInsertComputed(1,()=>{m.set(1,5);return 6}); return m.get(1)}); t(()=>new WeakMap().getOrInsert(1,2)); t(()=>new WeakMap().getOrInsertComputed(1,()=>1));t(()=>new WeakMap().getOrInsertComputed({},1)); t(()=>new WeakMap().getOrInsert({},2)); t(()=>WeakMap.prototype.getOrInsert.call(1));t(()=>WeakMap.prototype.getOrInsertComputed.call(1));t(()=>new WeakMap().getOrInsertComputed(1,1));
            t(()=>Math.sumPrecise([1e20,0.1,-1e20])); t(()=>Math.sumPrecise([])); t(()=>Object.is(Math.sumPrecise([-0,-0]),-0)); t(()=>Object.is(Math.sumPrecise([]),-0)); t(()=>Math.sumPrecise([1,'2'])); t(()=>Math.sumPrecise()); t(()=>Math.sumPrecise([NaN,'a'])); t(()=>Math.sumPrecise([Infinity,-Infinity])); t(()=>Math.sumPrecise([Infinity,1])); t(()=>Math.sumPrecise([1e308,1e308,-1e308])); t(()=>Math.sumPrecise([1e308,1e308])); t(()=>Math.sumPrecise([0.1,0.2,0.3])); t(()=>Math.sumPrecise([5e-324,-5e-324,1e-300])); t(()=>Math.sumPrecise([1n]));
            "#,
        &[
            "union {1,2,3,4} {1,2,3} {1,2,3} {1,2,3,4}",
            "S[m].call(1,s) TypeError: Method Set.prototype.union called on incompatible receiver 1",
            "s[m](1) TypeError: Set.prototype.union argument must be an object",
            "s[m]([]) TypeError: The .size property is NaN",
            "s[m]({size:NaN}) TypeError: The .size property is NaN",
            "s[m]({size:-1}) RangeError: '-1' is an invalid size",
            "s[m]({size:1}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){}}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has:1,keys(){}}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){},keys:1}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has(){return true},keys(){return 1}}) TypeError: Result of the keys method is not an object",
            "s[m]({size:1,has(){},keys(){return {next(){return 1}}}}) TypeError: Iterator result 1 is not an object",
            "{1,2,3,4} size,has,keys,k,next,n,n,n,n,n",
            "{9,1,2,3,4} size,has,keys,k,next,n,n,n,n,n",
            "intersection {3} {} {1} {1,2,3}",
            "S[m].call(1,s) TypeError: Method Set.prototype.intersection called on incompatible receiver 1",
            "s[m](1) TypeError: Set.prototype.intersection argument must be an object",
            "s[m]([]) TypeError: The .size property is NaN",
            "s[m]({size:NaN}) TypeError: The .size property is NaN",
            "s[m]({size:-1}) RangeError: '-1' is an invalid size",
            "s[m]({size:1}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){}}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has:1,keys(){}}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){},keys:1}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has(){return true},keys(){return 1}}) TypeError: Result of the keys method is not an object",
            "s[m]({size:1,has(){},keys(){return {next(){return 1}}}}) TypeError: Iterator result 1 is not an object",
            "{1,2,3} size,has,keys,k,next,n,n,n,n,n",
            "{} size,has,keys,h9",
            "difference {1,2} {1,2,3} {2,3} {}",
            "S[m].call(1,s) TypeError: Method Set.prototype.difference called on incompatible receiver 1",
            "s[m](1) TypeError: Set.prototype.difference argument must be an object",
            "s[m]([]) TypeError: The .size property is NaN",
            "s[m]({size:NaN}) TypeError: The .size property is NaN",
            "s[m]({size:-1}) RangeError: '-1' is an invalid size",
            "s[m]({size:1}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){}}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has:1,keys(){}}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){},keys:1}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has(){return true},keys(){return 1}}) TypeError: Result of the keys method is not an object",
            "s[m]({size:1,has(){},keys(){return {next(){return 1}}}}) TypeError: Iterator result 1 is not an object",
            "{} size,has,keys,k,next,n,n,n,n,n",
            "{9} size,has,keys,h9",
            "symmetricDifference {1,2,4} {1,2,3} {2,3} {4}",
            "S[m].call(1,s) TypeError: Method Set.prototype.symmetricDifference called on incompatible receiver 1",
            "s[m](1) TypeError: Set.prototype.symmetricDifference argument must be an object",
            "s[m]([]) TypeError: The .size property is NaN",
            "s[m]({size:NaN}) TypeError: The .size property is NaN",
            "s[m]({size:-1}) RangeError: '-1' is an invalid size",
            "s[m]({size:1}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){}}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has:1,keys(){}}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){},keys:1}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has(){return true},keys(){return 1}}) TypeError: Result of the keys method is not an object",
            "s[m]({size:1,has(){},keys(){return {next(){return 1}}}}) TypeError: Iterator result 1 is not an object",
            "{4} size,has,keys,k,next,n,n,n,n,n",
            "{9,1,2,3,4} size,has,keys,k,next,n,n,n,n,n",
            "isSubsetOf false false false true",
            "S[m].call(1,s) TypeError: Method Set.prototype.isSubsetOf called on incompatible receiver 1",
            "s[m](1) TypeError: Set.prototype.isSubsetOf argument must be an object",
            "s[m]([]) TypeError: The .size property is NaN",
            "s[m]({size:NaN}) TypeError: The .size property is NaN",
            "s[m]({size:-1}) RangeError: '-1' is an invalid size",
            "s[m]({size:1}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){}}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has:1,keys(){}}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){},keys:1}) TypeError: string \"keys\" is not a function",
            "ok false",
            "ok false",
            "false size,has,keys",
            "false size,has,keys,h9",
            "isSupersetOf false true true false",
            "S[m].call(1,s) TypeError: Method Set.prototype.isSupersetOf called on incompatible receiver 1",
            "s[m](1) TypeError: Set.prototype.isSupersetOf argument must be an object",
            "s[m]([]) TypeError: The .size property is NaN",
            "s[m]({size:NaN}) TypeError: The .size property is NaN",
            "s[m]({size:-1}) RangeError: '-1' is an invalid size",
            "s[m]({size:1}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){}}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has:1,keys(){}}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){},keys:1}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has(){return true},keys(){return 1}}) TypeError: Result of the keys method is not an object",
            "s[m]({size:1,has(){},keys(){return {next(){return 1}}}}) TypeError: Iterator result 1 is not an object",
            "false size,has,keys,k,next,n,n,n,n,r",
            "false size,has,keys",
            "isDisjointFrom false true false false",
            "S[m].call(1,s) TypeError: Method Set.prototype.isDisjointFrom called on incompatible receiver 1",
            "s[m](1) TypeError: Set.prototype.isDisjointFrom argument must be an object",
            "s[m]([]) TypeError: The .size property is NaN",
            "s[m]({size:NaN}) TypeError: The .size property is NaN",
            "s[m]({size:-1}) RangeError: '-1' is an invalid size",
            "s[m]({size:1}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){}}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has:1,keys(){}}) TypeError: string \"has\" is not a function",
            "s[m]({size:1,has(){},keys:1}) TypeError: string \"keys\" is not a function",
            "s[m]({size:1,has(){return true},keys(){return 1}}) TypeError: Result of the keys method is not an object",
            "s[m]({size:1,has(){},keys(){return {next(){return 1}}}}) TypeError: Iterator result 1 is not an object",
            "false size,has,keys,k,next,n,r",
            "true size,has,keys,h9",
            "ok 2",
            "ok 3 true",
            "ok 2",
            "new Map().getOrInsertComputed(1,2) TypeError: Map.prototype.getOrInsertComputed is not a function",
            "Map.prototype.getOrInsert.call(1) TypeError: Method Map.prototype.getOrInsert called on incompatible receiver 1",
            "Map.prototype.getOrInsertComputed.call(1) TypeError: Method Map.prototype.getOrInsertComputed called on incompatible receiver 1",
            "ok 6",
            "new WeakMap().getOrInsert(1,2) TypeError: Invalid value used as weak map key",
            "new WeakMap().getOrInsertComputed(1,()=>1) TypeError: Invalid value used as weak map key",
            "new WeakMap().getOrInsertComputed({},1) TypeError: WeakMap.prototype.getOrInsertComputed is not a function",
            "ok 2",
            "WeakMap.prototype.getOrInsert.call(1) TypeError: Method WeakMap.prototype.getOrInsert called on incompatible receiver 1",
            "WeakMap.prototype.getOrInsertComputed.call(1) TypeError: Method WeakMap.prototype.getOrInsertComputed called on incompatible receiver 1",
            "new WeakMap().getOrInsertComputed(1,1) TypeError: WeakMap.prototype.getOrInsertComputed is not a function",
            "ok 0.1",
            "ok 0",
            "ok true",
            "ok true",
            "Math.sumPrecise([1,'2']) TypeError: Type of 'Iterator value' must be 'number', found 'string'",
            "Math.sumPrecise() TypeError: Math.sumPrecise called on null or undefined",
            "Math.sumPrecise([NaN,'a']) TypeError: Type of 'Iterator value' must be 'number', found 'string'",
            "ok NaN",
            "ok Infinity",
            "ok 1e+308",
            "ok Infinity",
            "ok 0.6",
            "ok 1e-300",
            "Math.sumPrecise([1n]) TypeError: Type of 'Iterator value' must be 'number', found 'bigint'",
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

#[test]
fn texts_change_their_case_and_form() {
    check(
        r#"
            print('ΑΣ ΑΣΑ Σ Α.Σ ΑΣ. ΑΣ.Α a\u0301Σ\u0301'.toLowerCase(), 'ß ŉ ﬁ İ ı'.toUpperCase(), 'İ'.toLowerCase().length, 'e\u0301'.normalize().length, '\ud800É'.toLowerCase()=='\ud800é', 'x'.normalize('NFC')); try{'x'.normalize('y')}catch(e){print(e)}
            for (let f of ['NFC','NFD','NFKC','NFKD']) print([...'\u1e9b\u0323\ufb01\u212b\ud55c\u0958'.normalize(f)].map(c=>c.codePointAt().toString(16)).join());
            "#,
        &[
            "ας ασα σ α.ς ας. ασ.α áς́ SS ʼN FI İ I 2 1 true x",
            "RangeError: The normalization form should be one of NFC, NFD, NFKC, NFKD.",
            "1e9b,323,fb01,c5,d55c,915,93c",
            "17f,323,307,fb01,41,30a,1112,1161,11ab,915,93c",
            "1e69,66,69,c5,d55c,915,93c",
            "73,323,307,66,69,41,30a,1112,1161,11ab,915,93c",
        ],
    );
}

#[test]
fn texts_have_a_longest_length() {
    check(
        r#"
            function t(f){try{print('ok',String(f()).slice(0,60))}catch(e){print(String(f).slice(4),e)}}
            var x='a'; t(()=>{for(;;)x+=x}); t(()=>x.length); t(()=>'ab'.repeat(2**30)); t(()=>'a'.padEnd(2**30)); t(()=>[x,x].join()); t(()=>`${x}${x}`); t(()=>'a'.padEnd(536870888,'xyz').length);
            t(()=>'aXbXc'.replaceAll('X',"[$`|$&|$'|$$|$1|$<a>]")); t(()=>'abc'.replace(/(?<n>b)(c)?/,"[$`|$&|$'|$$|$1|$2|$3|$10|$01|$<n>|$<zz>|$<n]")); t(()=>'x'.repeat(1000).replace(/(x)/g,'$1$1').length); t(()=>'aaa'.replaceAll('','-')); t(()=>('q'.repeat(700)+'needle').replace('needle','$`').length); t(()=>'abc'.replace('b','$')); t(()=>'abc'.replace('b','$1$0$'));
            var y='1'.repeat(1<<20); t(()=>y.replace(/(.+)/g,'$1'.repeat(1<<16)).length);
            "#,
        &[
            "{for(;;)x+=x} RangeError: Invalid string length",
            "ok 268435456",
            "'ab'.repeat(2**30) RangeError: Invalid string length",
            "'a'.padEnd(2**30) RangeError: Invalid string length",
            "[x,x].join() RangeError: Invalid string length",
            "`${x}${x}` RangeError: Invalid string length",
            "ok 536870888",
            "ok a[a|X|bXc|$|$1|$<a>]b[aXb|X|c|$|$1|$<a>]c",
            "ok a[a|bc||$|b|c|$3|b0|b|b||$<n]",
            "ok 2000",
            "ok -a-a-a-",
            "ok 1400",
            "ok a$c",
            "ok a$1$0$c",
            "y.replace(/(.+)/g,'$1'.repeat(1<<16)).length RangeError: Invalid string length",
        ],
    );
}

#[test]
fn typed_array_methods_name_themselves() {
    check(
        r#"
            function t(f){try{print('ok',String(f()))}catch(e){print(String(f).slice(6),e)}}
            var U=Uint8Array, P=U.prototype, T=Object.getPrototypeOf(P), gone=new U(4); gone.buffer.transfer();
            for (let k of Object.getOwnPropertyNames(T).sort()) if (!['constructor', 'keys', 'reduce', 'findLastIndex'].includes(k) && typeof Object.getOwnPropertyDescriptor(T,k).value=='function') { try { print(k, T[k].call([])) } catch (e) { print(k, e+'') } try { print(k, T[k].call(gone, x=>1)) } catch (e) { print(k, e+'') } }
            class S extends U { static get [Symbol.species]() { return S.k } } S.k=function(){return []}; var s=new S(2);
            for (let k of ['map','filter','slice','subarray']) { try { print(k, s[k](x=>1)) } catch (e) { print(k, e+'') } }
            S.k=function(){return new U(0)}; for (let k of ['map','filter','slice','subarray']) { try { print(k, s[k](x=>1)) } catch (e) { print(k, e+'') } }
            S.k=function(){return new BigInt64Array(9)}; for (let k of ['map','filter','slice','subarray']) { try { print(k, s[k](x=>1)) } catch (e) { print(k, e+'') } }
            S.k=function(){return gone}; for (let k of ['map','filter','slice','subarray']) { try { print(k, s[k](x=>1)) } catch (e) { print(k, e+'') } }
            S.k=5; t(()=>s.map(x=>1)); S.k=()=>1; t(()=>s.map(x=>1)); t(()=>U.of.call(function(){return []})); t(()=>U.of.call(function(){return new U(0)},1)); t(()=>U.from.call(function(){return new U(0)},[1]));
            t(()=>U.of.call(Array,1)); t(()=>U.from.call({},1)); t(()=>U.from([],1)); t(()=>U.from([1n])); t(()=>new U({length:-1}).length); t(()=>new U([1,2],5).length);
            print(typeof (function*(){}).constructor, Object.getPrototypeOf(function*(){}).constructor.name, String(BigInt(new Date(0))));
            "#,
        &[
            "at TypeError: Method %TypedArray%.prototype.at called on incompatible receiver [object Array]",
            "at TypeError: Cannot perform %TypedArray%.prototype.at on a detached or out-of-bounds ArrayBuffer",
            "copyWithin TypeError: this is not a typed array.",
            "copyWithin TypeError: Cannot perform %TypedArray%.prototype.copyWithin on a detached or out-of-bounds ArrayBuffer",
            "entries TypeError: this is not a typed array.",
            "entries TypeError: Cannot perform %TypedArray%.prototype.entries on a detached or out-of-bounds ArrayBuffer",
            "every TypeError: this is not a typed array.",
            "every TypeError: Cannot perform %TypedArray%.prototype.every on a detached or out-of-bounds ArrayBuffer",
            "fill TypeError: this is not a typed array.",
            "fill TypeError: Cannot perform %TypedArray%.prototype.fill on a detached or out-of-bounds ArrayBuffer",
            "filter TypeError: this is not a typed array.",
            "filter TypeError: Cannot perform %TypedArray%.prototype.filter on a detached or out-of-bounds ArrayBuffer",
            "find TypeError: this is not a typed array.",
            "find TypeError: Cannot perform %TypedArray%.prototype.find on a detached or out-of-bounds ArrayBuffer",
            "findIndex TypeError: this is not a typed array.",
            "findIndex TypeError: Cannot perform %TypedArray%.prototype.findIndex on a detached or out-of-bounds ArrayBuffer",
            "findLast TypeError: this is not a typed array.",
            "findLast TypeError: Cannot perform %TypedArray%.prototype.findLast on a detached or out-of-bounds ArrayBuffer",
            "forEach TypeError: this is not a typed array.",
            "forEach TypeError: Cannot perform %TypedArray%.prototype.forEach on a detached or out-of-bounds ArrayBuffer",
            "includes TypeError: this is not a typed array.",
            "includes TypeError: Cannot perform %TypedArray%.prototype.includes on a detached or out-of-bounds ArrayBuffer",
            "indexOf TypeError: this is not a typed array.",
            "indexOf TypeError: Cannot perform %TypedArray%.prototype.indexOf on a detached or out-of-bounds ArrayBuffer",
            "join TypeError: Method %TypedArray%.prototype.join called on incompatible receiver [object Array]",
            "join TypeError: Cannot perform %TypedArray%.prototype.join on a detached or out-of-bounds ArrayBuffer",
            "lastIndexOf TypeError: this is not a typed array.",
            "lastIndexOf TypeError: Cannot perform %TypedArray%.prototype.lastIndexOf on a detached or out-of-bounds ArrayBuffer",
            "map TypeError: this is not a typed array.",
            "map TypeError: Cannot perform %TypedArray%.prototype.map on a detached or out-of-bounds ArrayBuffer",
            "reduceRight TypeError: this is not a typed array.",
            "reduceRight TypeError: Cannot perform %TypedArray%.prototype.reduceRight on a detached or out-of-bounds ArrayBuffer",
            "reverse TypeError: this is not a typed array.",
            "reverse TypeError: Cannot perform %TypedArray%.prototype.reverse on a detached or out-of-bounds ArrayBuffer",
            "set TypeError: this is not a typed array.",
            "set TypeError: Cannot perform %TypedArray%.prototype.set on a detached or out-of-bounds ArrayBuffer",
            "slice TypeError: Method %TypedArray%.prototype.slice called on incompatible receiver [object Array]",
            "slice TypeError: Cannot perform %TypedArray%.prototype.slice on a detached or out-of-bounds ArrayBuffer",
            "some TypeError: this is not a typed array.",
            "some TypeError: Cannot perform %TypedArray%.prototype.some on a detached or out-of-bounds ArrayBuffer",
            "sort TypeError: Method %TypedArray%.prototype.sort called on incompatible receiver [object Array]",
            "sort TypeError: Cannot perform %TypedArray%.prototype.sort on a detached or out-of-bounds ArrayBuffer",
            "subarray TypeError: Method %TypedArray%.prototype.subarray called on incompatible receiver [object Array]",
            "subarray TypeError: Cannot perform Construct on a detached ArrayBuffer",
            "toLocaleString TypeError: Method %TypedArray%.prototype.toLocaleString called on incompatible receiver [object Array]",
            "toLocaleString TypeError: Cannot perform %TypedArray%.prototype.toLocaleString on a detached or out-of-bounds ArrayBuffer",
            "toReversed TypeError: Method %TypedArray%.prototype.toReversed called on incompatible receiver [object Array]",
            "toReversed TypeError: Cannot perform %TypedArray%.prototype.toReversed on a detached or out-of-bounds ArrayBuffer",
            "toSorted TypeError: Method %TypedArray%.prototype.toSorted called on incompatible receiver [object Array]",
            "toSorted TypeError: Cannot perform %TypedArray%.prototype.toSorted on a detached or out-of-bounds ArrayBuffer",
            "toString ",
            "toString TypeError: Cannot perform %TypedArray%.prototype.join on a detached or out-of-bounds ArrayBuffer",
            "values TypeError: this is not a typed array.",
            "values TypeError: Cannot perform %TypedArray%.prototype.values on a detached or out-of-bounds ArrayBuffer",
            "with TypeError: this is not a typed array.",
            "with TypeError: Cannot perform %TypedArray%.prototype.with on a detached or out-of-bounds ArrayBuffer",
            "map TypeError: Method %TypedArray%.prototype.map called on incompatible receiver [object Array]",
            "filter TypeError: Method %TypedArray%.prototype.filter called on incompatible receiver [object Array]",
            "slice TypeError: Method %TypedArray%.prototype.slice called on incompatible receiver [object Array]",
            "subarray TypeError: Method %TypedArray%.prototype.subarray called on incompatible receiver [object Array]",
            "map TypeError: Derived TypedArray constructor created an array which was too small",
            "filter TypeError: Derived TypedArray constructor created an array which was too small",
            "slice TypeError: Derived TypedArray constructor created an array which was too small",
            "subarray ",
            "map TypeError: Cannot convert 1 to a BigInt",
            "filter TypeError: Cannot convert 0 to a BigInt",
            "slice TypeError: Cannot mix BigInt and other types, use explicit conversions",
            "subarray 0,0,0,0,0,0,0,0,0",
            "map TypeError: Cannot perform %TypedArray%.prototype.map on a detached or out-of-bounds ArrayBuffer",
            "filter TypeError: Cannot perform %TypedArray%.prototype.filter on a detached or out-of-bounds ArrayBuffer",
            "slice TypeError: Cannot perform %TypedArray%.prototype.slice on a detached or out-of-bounds ArrayBuffer",
            "subarray TypeError: Cannot perform %TypedArray%.prototype.subarray on a detached or out-of-bounds ArrayBuffer",
            "map(x=>1) TypeError: object.constructor[Symbol.species] is not a constructor",
            "map(x=>1) TypeError: object.constructor[Symbol.species] is not a constructor",
            "of.call(function(){return []}) TypeError: Method %TypedArray%.of called on incompatible receiver [object Array]",
            "of.call(function(){return new U(0)},1) TypeError: Derived TypedArray constructor created an array which was too small",
            "from.call(function(){return new U(0)},[1]) TypeError: Derived TypedArray constructor created an array which was too small",
            "of.call(Array,1) TypeError: Method %TypedArray%.of called on incompatible receiver [object Array]",
            "from.call({},1) TypeError: #<Object> is not a constructor",
            "from([],1) TypeError: number 1 is not a function",
            "from([1n]) TypeError: Cannot convert a BigInt value to a number",
            "ok 0",
            "ok 2",
            "function GeneratorFunction 0",
        ],
    );
}

#[test]
fn bytes_are_copied_from_any_place_to_any_other() {
    check(
        r#"
            var wrong = 0, all = 0, numbers = Array.from({ length: 40 }, (_, i) => i + 1);
            for (var from = 0; from < 18; from++) for (var to = 0; to < 18; to++) for (var count of [0, 1, 7, 8, 9, 15, 16, 17, 22]) {
                var one = new Uint8Array(numbers), two = new Uint8Array(40).fill(99);
                one.copyWithin(to, from, from + count);
                two.set(new Uint8Array(numbers).subarray(from, from + count), to);
                var cut = new Uint8Array(numbers).slice(from, from + count);
                var other = numbers.map((_, i) => i >= to && i < to + count ? numbers[i - to + from] : 99);
                all++;
                wrong += one.join() != [...numbers].copyWithin(to, from, from + count).join() || two.join() != other.join()
                    || cut.join() != numbers.slice(from, from + count).join();
            }
            print(all, wrong);
            "#,
        &["2916 0"],
    );
}

#[test]
fn typed_arrays_and_buffers() {
    check(
        r#"
            var a = new Uint8Array([1, 2, 300, -1, 'x', 2.7]); print(a, a.length, a[2], a[9], a['-0'], '1.5' in a, 0 in a, Object.keys(a).join(), Object.prototype.toString.call(a), a.byteLength, a.buffer.byteLength, a.constructor.name);
            var f = new Float64Array(a.buffer.slice(0).transfer(16)); f[1] = Math.PI; print(f[1], new Uint8Array(f.buffer, 8).join(), new Float32Array([1.1, NaN, -0]).join(), Object.is(new Float32Array([-0])[0], -0), new Float16Array([1.1, 65504, 1e9]).join());
            print(new Uint8ClampedArray([1.5, 2.5, -1, 300, NaN]).join(), new Int16Array([40000, -40000]).join(), new Uint32Array([-1]).join(), new BigInt64Array([2n ** 63n, -1n]).join(), new BigUint64Array([-1n])[0]);
            print(a.map(x => x * 2).join(), a.filter(x => x > 1).join(), a.slice(1, 3).join(), a.subarray(-2).join(), a.toSorted().join(), a.toReversed().join(), a.with(0, 9).join(), a.fill(7, 1, 3).join(), a.copyWithin(0, 3).join(), a.reverse().join(), a.indexOf(7), a.includes(255), a.reduce((x, y) => x + y), a.find(x => x > 100), a.at(-1), [...a.entries()].join('|'));
            var b = new Int32Array(4); b.set([1, 2], 1); b.set(new Uint8Array([9]), 3); print(b, Int32Array.from('123').join(), Int32Array.from([1, 2], x => x * 2).join(), Int32Array.of(1, 2.9).join(), new Float64Array([3, NaN, -0, 0, -5]).sort().join(), new Int8Array([3, 1, 2]).sort((x, y) => y - x).join(), Array.isArray(b), ArrayBuffer.isView(b));
            var d = new DataView(new ArrayBuffer(16), 1); d.setInt16(0, 258); d.setFloat32(3, 1.5, true); d.setBigInt64(7, -2n); print(d.getUint8(0), d.getInt16(0, true), d.getFloat32(3, true), d.getBigUint64(7), d.byteOffset, d.byteLength, d.getInt8(14), d.getFloat16(3));
            var r = new ArrayBuffer(4, { maxByteLength: 8 }), t = new Uint8Array(r); t[3] = 5; r.resize(8); print(t.length, t[3], t[7]); r.resize(2); print(t.length, t[3], r.resizable, r.maxByteLength); r.resize(8); print(t[3]); class U extends Uint8Array {} print(new U(3) instanceof U, new U(3).map(x => 1).constructor.name, JSON.stringify(new U(2)), Object.getOwnPropertyDescriptor(new U(1), 0).writable);
            a = new Uint8Array(3); a.foo = 1; a[5] = 1; a['1.5'] = 2; print(Object.keys(a).join(), delete a[0], delete a[7], Reflect.defineProperty(a, 0, { value: 3 }), a[0], Reflect.set(a, 9, 1), Reflect.has(a, 9)); for (var i of a) print(i);
            "#,
        &[
            "1,2,44,255,0,2 6 44 undefined undefined false true 0,1,2,3,4,5 [object Uint8Array] 6 6 Uint8Array",
            "3.141592653589793 24,45,68,84,251,33,9,64 1.100000023841858,NaN,0 true 1.099609375,65504,Infinity",
            "2,2,0,255,0 -25536,25536 4294967295 -9223372036854775808,-1 18446744073709551615",
            "2,4,88,254,0,4 2,44,255,2 2,44 0,2 0,1,2,2,44,255 2,0,255,44,2,1 9,2,44,255,0,2 1,7,7,255,0,2 255,0,2,255,0,2 2,0,255,2,0,255 -1 true 514 255 255 0,2|1,0|2,255|3,2|4,0|5,255",
            "0,1,2,9 1,2,3 2,4 1,2 -5,0,0,3,NaN 3,2,1 false true",
            "1 513 1.5 18446744073709551614 1 15 -2 0",
            "8 5 0",
            "2 undefined true 8",
            "0",
            "true U {\"0\":0,\"1\":0} true",
            "0,1,2,foo false true true 3 true false",
            "3",
            "0",
            "0",
        ],
    );
}

#[test]
fn typed_arrays_are_fixed_as_in_chrome() {
    check(
        r#"
            function t(f){try{print('ok',String(f()))}catch(e){print(String(f).slice(6),e)}}
            var U=Uint8Array, R=()=>new U(new ArrayBuffer(1,{maxByteLength:2}));
            t(()=>Object.isFrozen(new U(1))); t(()=>Object.isSealed(Object.preventExtensions(new U(1)))); t(()=>Object.isSealed(new U(1))); t(()=>Object.isFrozen(Object.preventExtensions(new U(0)))); t(()=>Object.isFrozen(Object.freeze(new U(0))));
            t(()=>Object.freeze(R())); t(()=>Object.seal(R())); t(()=>Object.preventExtensions(R())); t(()=>Reflect.preventExtensions(R()));
            t(()=>{var a=new U(1); a.x=1; try{Object.freeze(a)}catch(e){} return Object.isExtensible(a)+JSON.stringify(Object.getOwnPropertyDescriptor(a,'x'))});
            t(()=>{var a=new U(1); a.x=1; try{Object.seal(a)}catch(e){} return Object.isExtensible(a)+JSON.stringify(Object.getOwnPropertyDescriptor(a,'x'))});
            t(()=>Object.freeze(new Proxy({},{defineProperty(){return false},ownKeys(){return ['a']},getOwnPropertyDescriptor(){return {value:1,configurable:true}}})));
            t(()=>Object.freeze(new Proxy({},{preventExtensions(){return false}}))); t(()=>Object.seal(new Proxy({},{preventExtensions(){return false}}))); t(()=>Object.preventExtensions(new Proxy({},{preventExtensions(){return false}})));
            "#,
        &[
            "ok false",
            "ok true",
            "ok false",
            "ok true",
            "ok true",
            "ject.freeze(R()) TypeError: Cannot freeze",
            "ject.seal(R()) TypeError: Cannot seal",
            "ject.preventExtensions(R()) TypeError: Cannot prevent extensions",
            "ok false",
            "ok false{\"value\":1,\"writable\":false,\"enumerable\":true,\"configurable\":false}",
            "ok false{\"value\":1,\"writable\":true,\"enumerable\":true,\"configurable\":false}",
            "ject.freeze(new Proxy({},{defineProperty(){return false},ownKeys(){return ['a']},getOwnPropertyDescriptor(){return {value:1,configurable:true}}})) TypeError: 'ownKeys' on proxy: trap returned extra keys but proxy target is non-extensible",
            "ject.freeze(new Proxy({},{preventExtensions(){return false}})) TypeError: 'preventExtensions' on proxy: trap returned falsish",
            "ject.seal(new Proxy({},{preventExtensions(){return false}})) TypeError: 'preventExtensions' on proxy: trap returned falsish",
            "ject.preventExtensions(new Proxy({},{preventExtensions(){return false}})) TypeError: 'preventExtensions' on proxy: trap returned falsish",
        ],
    );
}

#[test]
fn typed_arrays_refuse_what_chrome_refuses() {
    check(
        r#"
            var U = Uint8Array, P = U.prototype, b8 = new ArrayBuffer(8), gone = new ArrayBuffer(8), held = new U(gone); gone.transfer();
            for (var f of [() => U(1), () => new U(-1), () => new U(1.5), () => new U(Symbol()), () => new Uint16Array(b8, 1), () => new Uint16Array(new ArrayBuffer(3)), () => new U(b8, 9), () => new U(b8, 4, 5), () => new U(gone), () => new BigInt64Array([1]), () => new U([1n])[0]])
                try { print('ok', String(f())) } catch (e) { print(String(f).slice(6), e) }
            for (var f of [() => P.length, () => P.at.call([]), () => P.fill.call(1), () => held.length, () => held.byteOffset, () => held.fill(1), () => held.map(x => x), () => held[0], () => new U(2).set([1, 2, 3]), () => new U(2).set([1], -1), () => new U(2).with(5, 1), () => new U(2).map(1), () => new U(0).reduce((a, b) => a), () => new U(2).sort(1), () => new U(new BigInt64Array(1))])
                try { print('ok', String(f())) } catch (e) { print(String(f).slice(6), e) }
            for (var f of [() => ArrayBuffer(1), () => new ArrayBuffer(-1), () => new ArrayBuffer(9, { maxByteLength: 8 }), () => b8.resize(1), () => gone.slice(0), () => gone.byteLength, () => ArrayBuffer.prototype.slice.call(1), () => DataView(b8), () => new DataView(1), () => new DataView(b8, 9), () => new DataView(b8, 1, 8), () => new DataView(b8).getInt32(6), () => new DataView(b8).getInt8(-1), () => new DataView(gone), () => new DataView(b8).setBigInt64(0, 1), () => DataView.prototype.getInt8.call(1), () => U.from(1), () => U.from.call(Array, []), () => U.of.call(1), () => Object.freeze(new U(1)), () => Object.defineProperty(new U(1), 0, { get() { } }), () => Object.defineProperty(new U(1), 5, { value: 1 })])
                try { print('ok', String(f())) } catch (e) { print(String(f).slice(6), e) }
            "#,
        &[
            "U(1) TypeError: Constructor Uint8Array requires 'new'",
            "new U(-1) RangeError: Invalid typed array length: -1",
            "ok 0",
            "new U(Symbol()) TypeError: Cannot convert a Symbol value to a number",
            "new Uint16Array(b8, 1) RangeError: start offset of Uint16Array should be a multiple of 2",
            "new Uint16Array(new ArrayBuffer(3)) RangeError: byte length of Uint16Array should be a multiple of 2",
            "new U(b8, 9) RangeError: Start offset 9 is outside the bounds of the buffer",
            "new U(b8, 4, 5) RangeError: Invalid typed array length: 5",
            "new U(gone) TypeError: Cannot perform Construct on a detached ArrayBuffer",
            "new BigInt64Array([1]) TypeError: Cannot convert 1 to a BigInt",
            "new U([1n])[0] TypeError: Cannot convert a BigInt value to a number",
            "P.length TypeError: Method get TypedArray.prototype.length called on incompatible receiver [object Object]",
            "P.at.call([]) TypeError: Method %TypedArray%.prototype.at called on incompatible receiver [object Array]",
            "P.fill.call(1) TypeError: this is not a typed array.",
            "ok 0",
            "ok 0",
            "held.fill(1) TypeError: Cannot perform %TypedArray%.prototype.fill on a detached or out-of-bounds ArrayBuffer",
            "held.map(x => x) TypeError: Cannot perform %TypedArray%.prototype.map on a detached or out-of-bounds ArrayBuffer",
            "ok undefined",
            "new U(2).set([1, 2, 3]) RangeError: offset is out of bounds",
            "new U(2).set([1], -1) RangeError: offset is out of bounds",
            "new U(2).with(5, 1) RangeError: Invalid typed array index",
            "new U(2).map(1) TypeError: 1 is not a function",
            "new U(0).reduce((a, b) => a) TypeError: Reduce of empty array with no initial value",
            "new U(2).sort(1) TypeError: The comparison function must be either a function or undefined: 1",
            "new U(new BigInt64Array(1)) TypeError: Cannot mix BigInt and other types, use explicit conversions",
            "ArrayBuffer(1) TypeError: Constructor ArrayBuffer requires 'new'",
            "new ArrayBuffer(-1) RangeError: Invalid array buffer length",
            "new ArrayBuffer(9, { maxByteLength: 8 }) RangeError: Invalid array buffer max length",
            "b8.resize(1) TypeError: Method ArrayBuffer.prototype.resize called on incompatible receiver #<ArrayBuffer>",
            "gone.slice(0) TypeError: Cannot perform ArrayBuffer.prototype.slice on a detached ArrayBuffer",
            "ok 0",
            "ArrayBuffer.prototype.slice.call(1) TypeError: Method ArrayBuffer.prototype.slice called on incompatible receiver 1",
            "DataView(b8) TypeError: Constructor DataView requires 'new'",
            "new DataView(1) TypeError: First argument to DataView constructor must be an ArrayBuffer",
            "new DataView(b8, 9) RangeError: Start offset 9 is outside the bounds of the buffer",
            "new DataView(b8, 1, 8) RangeError: Invalid DataView length 8",
            "new DataView(b8).getInt32(6) RangeError: Offset is outside the bounds of the DataView",
            "new DataView(b8).getInt8(-1) RangeError: Offset is outside the bounds of the DataView",
            "new DataView(gone) TypeError: Cannot perform DataView constructor on a detached ArrayBuffer",
            "new DataView(b8).setBigInt64(0, 1) TypeError: Cannot convert 1 to a BigInt",
            "DataView.prototype.getInt8.call(1) TypeError: Method DataView.prototype.getInt8 called on incompatible receiver 1",
            "ok ",
            "U.from.call(Array, []) TypeError: Method %TypedArray%.from called on incompatible receiver [object Array]",
            "U.of.call(1) TypeError: 1 is not a constructor",
            "Object.freeze(new U(1)) TypeError: Cannot freeze array buffer views with elements",
            "Object.defineProperty(new U(1), 0, { get() { } }) TypeError: Cannot redefine property: 0",
            "Object.defineProperty(new U(1), 5, { value: 1 }) TypeError: Invalid typed array index",
        ],
    );
}

#[test]
fn numbers_and_dates_are_written_as_the_locale_does() {
    check(
        r#"
            var d = new Date(1.7e12), say = f => { try { var r = f(); print(typeof r === "object" ? JSON.stringify(r) : r); } catch (e) { print(e.name + ": " + e.message); } };
            say(() => d.toLocaleDateString("de-DE", { weekday: "long", year: "numeric", month: "long", day: "numeric" }));
            say(() => d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) + "|" + d.toLocaleTimeString("en-US", { timeZone: "America/New_York", timeZoneName: "short" }));
            say(() => new Intl.DateTimeFormat("ja-JP", { dateStyle: "full", timeStyle: "short", timeZone: "Asia/Tokyo" }).format(d));
            say(() => new Intl.DateTimeFormat("th").format(d) + "|" + new Intl.DateTimeFormat("fa").format(d));
            say(() => new Intl.DateTimeFormat("en", { dateStyle: "medium" }).formatToParts(d));
            say(() => new Intl.DateTimeFormat("en-GB-u-hc-h12", { hour: "numeric", minute: "numeric" }).resolvedOptions());
            say(() => new Intl.DateTimeFormat("en", { dateStyle: "full", year: "numeric" }));
            say(() => new Intl.DateTimeFormat("en", { timeZone: "Mars/Olympus" }));
            say(() => new Intl.DateTimeFormat().format(NaN));
            say(() => [1234.5, d, 5n].toLocaleString("de", { maximumFractionDigits: 0 }));
            say(() => new Intl.NumberFormat("fr", { style: "currency", currency: "eur" }).formatToParts(-1234.567));
            say(() => new Intl.NumberFormat("en", { notation: "compact" }).resolvedOptions());
            say(() => ["en-IN", "de-CH", "ar-EG", "zh-TW"].map(l => new Intl.NumberFormat(l, { notation: "compact", compactDisplay: "long" }).format(123456789) + " " + (1234567.891).toLocaleString(l)).join("|"));
            say(() => new Intl.NumberFormat("en", { style: "unit", unit: "kilometer-per-hour", unitDisplay: "long" }).format("12345678901234567890.5"));
            say(() => new Intl.NumberFormat("en", { style: "currency" }));
            say(() => new Intl.NumberFormat("en_US"));
            say(() => Intl.NumberFormat.prototype.format);
            var order = []; new Intl.NumberFormat({ get length() { order.push("length"); return 0; } }, new Proxy({}, { get: (t, k) => { order.push(k); } })); print(order.join());
            var f = new Intl.NumberFormat("en"); print(f.format === f.format, f.format.name === "", [3000, 1].map(f.format).join(";"));
            say(() => ["en", "ru", "ar", "pl"].map(l => [0, 1, 2, 3, 5, 11, 21, 1.5].map(n => new Intl.PluralRules(l).select(n)).join()).join("|"));
            say(() => Intl.PluralRules());
            say(() => Intl.getCanonicalLocales(["EN-us", "zh-hant-tw", "iw", "en-US"]).join() + Intl.NumberFormat.supportedLocalesOf(["en", "xx", "de-DE-u-nu-latn"]).join() + Intl.supportedValuesOf("timeZone").length);
        "#,
        &[
            "Dienstag, 14. November 2023",
            "10:13 PM|5:13:20 PM EST",
            "2023年11月15日水曜日 7:13",
            "14/11/2566|۱۴۰۲/۸/۲۳",
            r#"[{"type":"month","value":"Nov"},{"type":"literal","value":" "},{"type":"day","value":"14"},{"type":"literal","value":", "},{"type":"year","value":"2023"}]"#,
            r#"{"locale":"en-GB-u-hc-h12","calendar":"gregory","numberingSystem":"latn","timeZone":"UTC","hourCycle":"h12","hour12":true,"hour":"numeric","minute":"2-digit"}"#,
            "TypeError: Invalid option : option",
            "RangeError: Invalid time zone specified: Mars/Olympus",
            "RangeError: Invalid time value",
            "1.235,14.11.2023, 22:13:20,5",
            r#"[{"type":"minusSign","value":"-"},{"type":"integer","value":"1"},{"type":"group","value":" "},{"type":"integer","value":"234"},{"type":"decimal","value":","},{"type":"fraction","value":"57"},{"type":"literal","value":" "},{"type":"currency","value":"€"}]"#,
            r#"{"locale":"en","numberingSystem":"latn","style":"decimal","minimumIntegerDigits":1,"minimumFractionDigits":0,"maximumFractionDigits":0,"minimumSignificantDigits":1,"maximumSignificantDigits":2,"useGrouping":"min2","notation":"compact","compactDisplay":"short","signDisplay":"auto","roundingIncrement":1,"roundingMode":"halfExpand","roundingPriority":"morePrecision","trailingZeroDisplay":"auto"}"#,
            "12 crore 12,34,567.891|123 Millionen 1'234'567.891|١٢٣ مليون ١٬٢٣٤٬٥٦٧٫٨٩١|1.2億 1,234,567.891",
            "12,345,678,901,234,567,890.5 kilometers per hour",
            "TypeError: Currency code is required with currency style.",
            "RangeError: Invalid language tag: en_US",
            "TypeError: Method UnwrapNumberFormat called on incompatible receiver #<NumberFormat>",
            "length,localeMatcher,numberingSystem,style,currency,currencyDisplay,currencySign,unit,unitDisplay,notation,minimumIntegerDigits,minimumFractionDigits,maximumFractionDigits,minimumSignificantDigits,maximumSignificantDigits,roundingIncrement,roundingMode,roundingPriority,trailingZeroDisplay,compactDisplay,useGrouping,signDisplay",
            "true true 3,000;1",
            "other,one,other,other,other,other,other,other|many,one,few,few,many,many,one,other|zero,one,two,few,few,many,many,other|many,one,few,few,many,many,many,other",
            "TypeError: Constructor Intl.PluralRules requires 'new'",
            "en-US,zh-Hant-TW,heen,de-DE-u-nu-latn418",
        ],
    );
}

#[test]
fn texts_lists_and_times_are_as_the_locale_has_them() {
    check(
        r#"
            var say = f => { try { var r = f(); print(typeof r === "object" ? JSON.stringify(r) : r); } catch (e) { print(e.name + ": " + e.message); } };
            say(() => ["z", "\u00E4", "a", "Z", "10", "9", "A"].sort(new Intl.Collator("de").compare));
            say(() => ["z", "\u00E4", "a", "Z", "10", "9"].sort(new Intl.Collator("sv", { numeric: true }).compare));
            say(() => ["\u4E00", "\u611B", "a", "\u4E19"].sort((a, b) => a.localeCompare(b, "zh-TW")));
            say(() => ["a".localeCompare("A", undefined, { sensitivity: "base" }), "r\u00E9sum\u00E9".localeCompare("resume"), "a".localeCompare("b"), "a".localeCompare()]);
            say(() => new Intl.Collator("de-u-kn", { usage: "sort", caseFirst: "upper", collation: "phonebk" }).resolvedOptions());
            say(() => Intl.Collator.prototype.compare);
            say(() => "i\u0131\u0130I".toLocaleUpperCase("tr") + "i\u0131\u0130I".toLocaleLowerCase(["az-AZ", "en"]) + "i".toLocaleUpperCase());
            say(() => ["en", "es", "he"].map(l => new Intl.ListFormat(l).format(["a", "b", "isla"]) + "|" + new Intl.ListFormat(l, { type: "disjunction", style: "short" }).format(["x", "8"])));
            say(() => new Intl.ListFormat("en").formatToParts(new Set(["a", "b", "c"])));
            var ended = 0, items = { *[Symbol.iterator]() { try { yield "a"; yield 1; } finally { ended++; } } };
            say(() => new Intl.ListFormat("en").format(items)); print(ended);
            say(() => new Intl.ListFormat("en", null));
            say(() => ["en", "de", "ar"].map(l => [[1, "day"], [-1, "days"], [0, "day"], [-0, "month"], [3, "week"], [-1234.5678, "years"]].map(([v, u]) => new Intl.RelativeTimeFormat(l, { numeric: "auto" }).format(v, u)).join("|")));
            say(() => new Intl.RelativeTimeFormat("en", { style: "narrow" }).formatToParts(-1234.5, "day"));
            say(() => new Intl.RelativeTimeFormat("en").format(1, "eon"));
            say(() => new Intl.RelativeTimeFormat("en").format(Infinity, "day"));
            say(() => new Intl.RelativeTimeFormat("ar-EG").resolvedOptions());
        "#,
        &[
            r#"["10","9","a","A","ä","z","Z"]"#,
            r#"["9","10","a","z","Z","ä"]"#,
            r#"["一","丙","愛","a"]"#,
            "[0,1,-1,-1]",
            r#"{"locale":"de-u-co-phonebk-kn","usage":"sort","sensitivity":"variant","ignorePunctuation":false,"collation":"phonebk","numeric":true,"caseFirst":"upper"}"#,
            "TypeError: Method get Intl.Collator.prototype.compare called on incompatible receiver #<Collator>",
            "İIİIiıiıI",
            r#"["a, b, and isla|x or 8","a, b e isla|x u 8","a, b ו-isla|x או 8"]"#,
            r#"[{"type":"element","value":"a"},{"type":"literal","value":", "},{"type":"element","value":"b"},{"type":"literal","value":", and "},{"type":"element","value":"c"}]"#,
            "TypeError: Iterable yielded 1 which is not a string",
            "1",
            "TypeError: invalid_argument",
            r#"["tomorrow|yesterday|today|this month|in 3 weeks|1,234.568 years ago","morgen|gestern|heute|diesen Monat|in 3 Wochen|vor 1.234,568 Jahren","غدًا|أمس|اليوم|هذا الشهر|خلال 3 أسابيع|قبل 1,234.568 سنة"]"#,
            r#"[{"type":"integer","value":"1","unit":"day"},{"type":"group","value":",","unit":"day"},{"type":"integer","value":"234","unit":"day"},{"type":"decimal","value":".","unit":"day"},{"type":"fraction","value":"5","unit":"day"},{"type":"literal","value":"d ago"}]"#,
            "RangeError: Invalid unit argument for Intl.RelativeTimeFormat.prototype.format() 'eon'",
            "RangeError: Value need to be finite number for Intl.RelativeTimeFormat.prototype.format()",
            r#"{"locale":"ar-EG","style":"long","numeric":"always","numberingSystem":"arab"}"#,
        ],
    );
}

/// Functions with more of everything than a frame has cells: what waits, bindings, parameters, arguments.
#[test]
fn a_function_has_as_much_of_everything_as_it_wants() {
    let expected: Vec<&str> = include_str!("texts/wide.txt").lines().collect();
    let store = Store::new();
    for quantum in [1000, 7] {
        let (mut world, _) = begin(&store, include_str!("texts/wide.js"));
        let mut interpreter = Interpreter::new(&store);
        let rest = finish(&mut interpreter, &mut world, quantum);
        assert!(matches!(rest, Rest::Done(_)), "{rest:?}");
        assert_eq!(lines(&interpreter), expected);
    }
}

/// V8's `Error.stackTraceLimit` may be any number.
/// A call without end throws, by whichever way the page calls itself, and what caught it goes on.
#[test]
fn calls_without_end_throw() {
    // In one go alone: a trace at every instruction would go through the whole stack each time.
    check_once(
        "const ends = f => { try { return f(); } catch (e) { return e instanceof RangeError && e.message; } };
         const object = { toString() { return String(object); }, get own() { return object.own; } }, other = new Proxy({}, {});
         Object.setPrototypeOf(other, other);
         print(ends(function f() { return 1 + f(); }));
         print(ends(() => String(object)));
         print(ends(() => object.own));
         print(ends(() => other.any));
         print(ends(function f() { [1].forEach(f); }));
         print(ends(function f() { 'a'.replace(/a/, f); }));
         class Own { constructor() { new Own; } }
         print(ends(() => new Own));
         let list = []; for (let i = 0; i < 100000; i++) list = [list];
         print(ends(() => JSON.stringify(list).length), ends(() => (n => { const f = n => n && f(n - 1) + 1; return f(n); })(20000)));",
        &[
            "Maximum call stack size exceeded",
            "Maximum call stack size exceeded",
            "Maximum call stack size exceeded",
            "Maximum call stack size exceeded",
            "Maximum call stack size exceeded",
            "Maximum call stack size exceeded",
            "Maximum call stack size exceeded",
            "200002 20000",
        ],
    );
}

#[test]
fn a_stack_of_no_most_calls_is_shown_whole() {
    check(
        "Error.stackTraceLimit = Infinity; let f = n => n ? f(n - 1) : new Error('deep').stack.split('\\n').length; print(f(40));",
        &["43"],
    );
}

/// Modules that WPT's `wasm-module-builder.js` made: one whose `sum` calls itself and whose `wide` does so without end, with 3000 locals; and
/// one with a memory, two tables, and an import `f` that `all` calls.
const DEEP: &str = "AGFzbQEAAAABCQJgAX8Bf2AAAAMDAgABBw4CA3N1bQAABHdpZGUAAQoeAhQAIAAEfyAAIABBAWsQAGoFQQALCwcBuBd+EAELABMEbmFtZQEMAgADc3VtAQR3aWRl";
const MANY: &str = "AGFzbQEAAAABZRNgAABgAX8Bf2AEfn18bwJ/fmAAAGAAAGABfwF/YAJ/fwF/YAJ/fwF/YAF8AX9gAX8AYAF/AX9gA39/fwBgA39/fwBgA39/fwBgA39/fwBgAX8Bb2ACf28AYAR+fXxvAn9+YAAAAgcBAW0BZgACAxEQAwQFBgcICQoLDA0ODxAREgQJAnABAwVvAQMFBQQBAQEBB2ESA21lbQIAAXQBAAJ1bgABA3JlYwACAmxkAAMDZGl2AAQDcmVtAAUCdHIABgJjaQAHAmNzAAgCbWMACQJtZgAKAm1pAAsCdGMADAJ0ZwANAnRzAA4DYWxsAA8Ec3BpbgAQCQcBAEEBCwEBDAEBCpIBEAMAAAsEABACCwcAIAAoAgALBwAgACABbQsHACAAIAFvCwUAIACqCwcAIAARAAALCQAgACAAEQEACwwAIAAgASAC/AoAAAsLACAAIAEgAvwLAAsMACAAIAEgAvwIAAALDAAgACABIAL8DgAACwYAIAAlAQsIACAAIAEmAQsMACAAIAEgAiADEAALBwADQAwACwsLBQEBAgECAE4EbmFtZQFHEAECdW4CA3JlYwMCbGQEA2RpdgUDcmVtBgJ0cgcCY2kIAmNzCQJtYwoCbWYLAm1pDAJ0Yw0CdGcOAnRzDwNhbGwQBHNwaW4=";

fn wasm(rest: &str) -> String {
    format!(
        "const deep = new WebAssembly.Instance(new WebAssembly.Module(Uint8Array.fromBase64('{DEEP}'))).exports;
        const many = f => new WebAssembly.Instance(new WebAssembly.Module(Uint8Array.fromBase64('{MANY}')), {{ m: {{ f }} }}).exports;
        const t = f => {{ try {{ return f(); }} catch (error) {{ return error.name; }} }};
        {rest}"
    )
}

/// An activation goes on wherever it rested: in a frame, in the middle of a copy, and in a call of a script that calls the module.
#[test]
fn a_module_rests_at_every_instruction() {
    check(
        &wasm(
            "print(deep.sum(20));
            const e = many((a, b, c, d) => { e.mf(8, 1, 40000); e.mc(12, 8, 40000); return [e.ld(40010), BigInt(e.div(7, 2))]; });
            print(e.all(1n, 2, 3, 'x'), e.ld(4), e.ld(5), e.ld(40009), t(() => e.div(1, 0)), t(() => e.ci(1)));
            e.ts(0, e); print(e.tg(0) === e, e.tg(1), t(() => e.tg(3)));",
        ),
        &["210", "257,3 0 16777216 65793 RuntimeError RuntimeError", "true null RuntimeError"],
    );
}

/// Structures, arrays, casts and what initializes globals, tables and segments; made by Chrome 159, which printed the lines of
/// `texts/wasm_gc.txt`.
#[test]
fn a_module_keeps_structures_and_arrays() {
    let expected: Vec<&str> = include_str!("texts/wasm_gc.txt").lines().collect();
    check(include_str!("texts/wasm_gc.js"), &expected);
}

/// Buffers that agents share and the operations on them; made by Chrome 159, which printed the lines of `texts/atomics.txt`.
#[test]
fn agents_share_bytes() {
    let expected: Vec<&str> = include_str!("texts/atomics.txt").lines().collect();
    check(include_str!("texts/atomics.js"), &expected);
}

/// The threads proposal: its instructions, and memories that agents share; made by Chrome 159, which printed the lines of
/// `texts/wasm_threads.txt`.
#[test]
fn modules_share_a_memory() {
    let expected: Vec<&str> = include_str!("texts/wasm_threads.txt").lines().collect();
    check(include_str!("texts/wasm_threads.js"), &expected);
}

/// The frames of a call that is deeper than what lies outside of the records at once. Chrome 159 has no room for the first: how deep calls go is
/// left to each engine.
#[test]
fn a_module_calls_deeply() {
    check_once(
        &wasm("print(deep.sum(60000), t(deep.wide));"),
        &["1800030000 RangeError"],
    );
}

/// A site that read a global name, or a property beyond the cells of its object's row, reads what is there now, whatever became of the object's
/// other keys.
#[test]
fn what_a_site_remembers_is_there_still() {
    let source = r#"
var first = 1;
for (let i = 0; i < 700; i++) globalThis["g" + i] = i;
const read = () => { try { return g5; } catch (e) { return e.message; } };
const has = () => typeof g5;
print(read(), read(), has());
g5 = "written";
print(read(), first);
delete globalThis.g3;
print(read(), read());
delete globalThis.g5;
print(read(), has());
for (let i = 0; i < 400; i++) delete globalThis["g" + (i + 100)];
globalThis.g5 = "again";
print(read(), read(), has());
Object.defineProperty(globalThis, "g5", { get() { return "got " + first++; }, configurable: true });
print(read(), read(), has());
Object.defineProperty(globalThis, "g5", { value: "fixed", configurable: true });
print(read(), read());
delete globalThis.g5;
const large = () => { const o = {}; for (let i = 0; i < 40; i++) o["k" + i] = i; return o; };
const far = (o) => o.k39, put = (o, v) => { o.k38 = v; o.other = v; return o.k38 + o.other; };
const [a, b] = [large(), large()];
print(far(a), far(b), far(a), put(a, 1), put(b, 2), put(a, 3), a.k38, b.k38, Object.keys(b).length, a.other);
const heir = Object.create(a);
const above = (o) => o.k37;
print(above(heir), above(heir)); a.k37 = "changed"; print(above(heir)); delete a.k36; print(above(heir), a.k39); heir.k37 = 0; print(above(heir));
"#;
    let expected = [
        "5 5 number",
        "written 1",
        "written written",
        "g5 is not defined undefined",
        "again again string",
        "got 1 got 2 string",
        "fixed fixed",
        "39 39 39 2 4 6 3 2 41 3",
        "37 37",
        "changed",
        "changed 39",
        "0",
    ];
    check(source, &expected);
}

/// What an algorithm does at its edges, and where an error stands; made by Chrome 159, which printed the lines of `texts/edges.txt`.
#[test]
fn edges_are_as_in_chrome() {
    let expected: Vec<&str> = include_str!("texts/edges.txt").lines().collect();
    check(include_str!("texts/edges.js"), &expected);
}

/// What the messages of errors say; made by Chrome 159, which printed the lines of `texts/errors.txt`.
#[test]
fn errors_say_what_chrome_says() {
    let expected: Vec<&str> = include_str!("texts/errors.txt").lines().collect();
    check(include_str!("texts/errors.js"), &expected);
}

/// `using`, and stacks of what is disposed of; made by Chrome 159, which printed the lines of `texts/disposal.txt`.
#[test]
fn resources_are_disposed_of() {
    let expected: Vec<&str> = include_str!("texts/disposal.txt").lines().collect();
    check(include_str!("texts/disposal.js"), &expected);
}

/// `Array.fromAsync`; made by Chrome 159, which printed the lines of `texts/from_async.txt`.
#[test]
fn an_array_waits_for_what_it_is_of() {
    let expected: Vec<&str> = include_str!("texts/from_async.txt").lines().collect();
    check(include_str!("texts/from_async.js"), &expected);
}

/// The builtins of WebAssembly for texts; made by Chrome 159, which printed the lines of `texts/wasm_strings.txt`.
#[test]
fn a_module_has_the_functions_of_texts() {
    let expected: Vec<&str> = include_str!("texts/wasm_strings.txt").lines().collect();
    check(include_str!("texts/wasm_strings.js"), &expected);
}

/// Memories and tables of WebAssembly with addresses of 64 bits, and several memories of a module; made by Chrome 159, which printed the
/// lines of `texts/wasm_wide.txt`.
#[test]
fn a_module_has_memories_of_each_width() {
    let expected: Vec<&str> = include_str!("texts/wasm_wide.txt").lines().collect();
    check(include_str!("texts/wasm_wide.js"), &expected);
}
